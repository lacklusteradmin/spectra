// Cardano staking transactions as cardano-serialization-lib builds them,
// each spending one output of the wallet's base address and witnessed by
// its payment key and its stake key: registering the stake key with its
// deposit and delegating to a pool; delegating the vote to a DRep key, to
// always-abstain and to always-no-confidence; withdrawing rewards; and
// withdrawing the rest and deregistering for the deposit's refund. Each
// with its body, signed transaction and the protocol's minimum fee.
// NODE_PATH=tests/vectors/node_modules node tests/vectors/generate-cardano-staking-vectors.cjs
const fs = require('node:fs');
const bip39 = require('bip39');
const { bech32 } = require('bech32');
const CSL = require('@emurgo/cardano-serialization-lib-nodejs');

const PHRASE = 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about';
const harden = (n) => 0x80000000 + n;
const keys = CSL.Bip32PrivateKey.from_bip39_entropy(Buffer.from(bip39.mnemonicToEntropy(PHRASE), 'hex'), Buffer.from(''))
  .derive(harden(1852)).derive(harden(1815)).derive(harden(0));
const payment = keys.derive(0).derive(0);
const stake = keys.derive(2).derive(0);
const stakeCredential = CSL.Credential.from_keyhash(stake.to_public().to_raw_key().hash());
const sender = CSL.BaseAddress.new(1, CSL.Credential.from_keyhash(payment.to_public().to_raw_key().hash()), stakeCredential)
  .to_address();
const rewardAddress = CSL.RewardAddress.new(1, stakeCredential);
const POOL = 'pool1pu5jlj4q9w9jlxeu370a3c9myx47md5j5m2str0naunn2q3lkdy';
const DREP_KEY_HASH = '00'.repeat(1) + 'ab'.repeat(27);
// CIP-129: a key DRep's id is its hash behind the header 0x22.
const drepId = bech32.encode('drep', bech32.toWords(Buffer.from('22' + DREP_KEY_HASH, 'hex')), 1023);
const poolHash = CSL.Ed25519KeyHash.from_bech32(POOL);

const cases = [
  {
    name: 'register-and-delegate',
    certificates: [
      CSL.Certificate.new_stake_registration(CSL.StakeRegistration.new_with_explicit_deposit(stakeCredential, CSL.BigNum.from_str('2000000'))),
      CSL.Certificate.new_stake_delegation(CSL.StakeDelegation.new(stakeCredential, poolHash)),
    ],
    withdrawal: '0',
    change: '7800000',
  },
  {
    name: 'delegate-vote-key',
    certificates: [
      CSL.Certificate.new_vote_delegation(CSL.VoteDelegation.new(stakeCredential,
        CSL.DRep.new_key_hash(CSL.Ed25519KeyHash.from_hex(DREP_KEY_HASH)))),
    ],
    withdrawal: '0',
    change: '9800000',
  },
  {
    name: 'delegate-vote-abstain',
    certificates: [CSL.Certificate.new_vote_delegation(CSL.VoteDelegation.new(stakeCredential, CSL.DRep.new_always_abstain()))],
    withdrawal: '0',
    change: '9800000',
  },
  {
    name: 'delegate-vote-no-confidence',
    certificates: [CSL.Certificate.new_vote_delegation(CSL.VoteDelegation.new(stakeCredential, CSL.DRep.new_always_no_confidence()))],
    withdrawal: '0',
    change: '9800000',
  },
  {
    name: 'withdraw',
    certificates: [],
    withdrawal: '1500000',
    change: '11300000',
  },
  {
    name: 'withdraw-and-deregister',
    certificates: [
      CSL.Certificate.new_stake_deregistration(CSL.StakeDeregistration.new_with_explicit_refund(stakeCredential, CSL.BigNum.from_str('2000000'))),
    ],
    withdrawal: '1500000',
    change: '13300000',
  },
].map((c) => {
  const inputs = CSL.TransactionInputs.new();
  inputs.add(CSL.TransactionInput.new(CSL.TransactionHash.from_bytes(Buffer.alloc(32, 0x11)), 0));
  const outputs = CSL.TransactionOutputs.new();
  outputs.add(CSL.TransactionOutput.new(sender, CSL.Value.new(CSL.BigNum.from_str(c.change))));
  const body = CSL.TransactionBody.new_tx_body(inputs, outputs, CSL.BigNum.from_str('200000'));
  body.set_ttl(CSL.BigNum.from_str('5000'));
  if (c.certificates.length) {
    const certs = CSL.Certificates.new();
    for (const cert of c.certificates) certs.add(cert);
    body.set_certs(certs);
  }
  if (c.withdrawal !== '0') {
    const withdrawals = CSL.Withdrawals.new();
    withdrawals.insert(rewardAddress, CSL.BigNum.from_str(c.withdrawal));
    body.set_withdrawals(withdrawals);
  }
  const fixed = CSL.FixedTransaction.new_from_body_bytes(body.to_bytes());
  fixed.sign_and_add_vkey_signature(payment.to_raw_key());
  fixed.sign_and_add_vkey_signature(stake.to_raw_key());
  const signed = CSL.Transaction.from_bytes(fixed.to_bytes());
  return {
    name: c.name,
    withdrawal: c.withdrawal,
    change: c.change,
    body: Buffer.from(body.to_bytes()).toString('hex'),
    transaction: Buffer.from(fixed.to_bytes()).toString('hex'),
    min_fee: CSL.min_fee(signed, CSL.LinearFee.new(CSL.BigNum.from_str('44'), CSL.BigNum.from_str('155381'))).to_str(),
  };
});

fs.writeFileSync('core/tests/fixtures/cardano-staking.json', JSON.stringify({
  provenance: '@emurgo/cardano-serialization-lib-nodejs 17.0.0, bip39 3.1.0, bech32 2.0.0',
  phrase: PHRASE,
  sender: sender.to_bech32(),
  stake_address: rewardAddress.to_address().to_bech32(),
  stake_key_hash: stake.to_public().to_raw_key().hash().to_hex(),
  pool: POOL,
  pool_key_hash: poolHash.to_hex(),
  drep: drepId,
  drep_key_hash: DREP_KEY_HASH,
  input: { tx_hash: '11'.repeat(32), tx_index: 0, lovelace: '10000000' },
  fee: '200000',
  ttl: 5000,
  deposit: '2000000',
  cases,
}, null, 2) + '\n');
