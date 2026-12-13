// CIP-30 as cardano-serialization-lib and cardano-message-signing write it,
// for the wallet of the ABANDON phrase: a dApp's transaction that spends
// outputs of the wallet's own address, of its change address at 1/0 and of
// a script, puts up collateral, mints, delegates the stake key's vote,
// withdraws its rewards, names it as a required signer and carries a
// CIP-20 message, with the vkey witnesses the wallet's keys add; a second
// that also spends another key's output; a third that spends outputs of the
// wallet's payment key at its enterprise address and under another stake
// key, puts one up as collateral, withdraws the stake key's rewards,
// deregisters it and pays everything to another key, once with the
// refund named and once without; the wallet's unspent output and balance
// as `getUtxos` and `getBalance` return them; and `signData` of bytes by
// the wallet's address and by its reward address.
// NODE_PATH=tests/vectors/node_modules node tests/vectors/generate-cardano-dapp-vectors.cjs
const fs = require('node:fs');
const bip39 = require('bip39');
const CSL = require('@emurgo/cardano-serialization-lib-nodejs');
const MSG = require('@emurgo/cardano-message-signing-nodejs');

const PHRASE = 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about';
const harden = (n) => 0x80000000 + n;
const root = CSL.Bip32PrivateKey.from_bip39_entropy(Buffer.from(bip39.mnemonicToEntropy(PHRASE), 'hex'), Buffer.from(''));
const account = root.derive(harden(1852)).derive(harden(1815)).derive(harden(0));
const payment = account.derive(0).derive(0);
const change = account.derive(1).derive(0);
const stake = account.derive(2).derive(0);
const other = root.derive(harden(1852)).derive(harden(1815)).derive(harden(1)).derive(0).derive(0);
const otherStake = root.derive(harden(1852)).derive(harden(1815)).derive(harden(1)).derive(2).derive(0);
const keyHash = (key) => key.to_public().to_raw_key().hash();
const stakeCredential = CSL.Credential.from_keyhash(keyHash(stake));
const base = (key) => CSL.BaseAddress.new(1, CSL.Credential.from_keyhash(keyHash(key)), stakeCredential).to_address();
const own = base(payment);
const second = base(change);
const stranger = CSL.EnterpriseAddress.new(1, CSL.Credential.from_keyhash(keyHash(other))).to_address();
// The wallet's payment key with no stake key, and under another's.
const ownEnterprise = CSL.EnterpriseAddress.new(1, CSL.Credential.from_keyhash(keyHash(payment))).to_address();
const ownElsewhere = CSL.BaseAddress.new(1, CSL.Credential.from_keyhash(keyHash(payment)), CSL.Credential.from_keyhash(keyHash(otherStake))).to_address();
const SCRIPT_HASH = 'cc'.repeat(28);
const script = CSL.EnterpriseAddress.new(1, CSL.Credential.from_scripthash(CSL.ScriptHash.from_hex(SCRIPT_HASH))).to_address();
const reward = CSL.RewardAddress.new(1, stakeCredential).to_address();

const TOKEN_POLICY = 'aa'.repeat(28);
const TOKEN_NAME = Buffer.from('MIN').toString('hex');
const MINT_POLICY = 'bb'.repeat(28);
const MINT_NAME = Buffer.from('Spectra').toString('hex');
const big = (n) => CSL.BigNum.from_str(String(n));
const value = (lovelace, tokens) => {
  const v = CSL.Value.new(big(lovelace));
  if (tokens) {
    const ma = CSL.MultiAsset.new();
    const assets = CSL.Assets.new();
    assets.insert(CSL.AssetName.new(Buffer.from(TOKEN_NAME, 'hex')), big(tokens));
    ma.insert(CSL.ScriptHash.from_hex(TOKEN_POLICY), assets);
    v.set_multiasset(ma);
  }
  return v;
};
const input = (byte, index) => CSL.TransactionInput.new(CSL.TransactionHash.from_bytes(Buffer.alloc(32, byte)), index);
const inputs = (...list) => {
  const set = CSL.TransactionInputs.new();
  for (const i of list) set.add(i);
  return set;
};
const utxo = (byte, index, address, lovelace, tokens) => ({
  tx_hash: Buffer.alloc(32, byte).toString('hex'), tx_index: index, address: address.to_bech32(),
  value: String(lovelace), is_spent: false,
  asset_list: tokens ? [{ policy_id: TOKEN_POLICY, asset_name: TOKEN_NAME, quantity: String(tokens) }] : [],
});

// The outputs the transactions spend, as Koios's `utxo_info` reports them.
const outputs = [
  utxo(0x11, 0, own, 10000000, 100),
  utxo(0x12, 1, second, 5000000),
  utxo(0x13, 0, script, 2000000),
  utxo(0x14, 2, own, 5000000),
  utxo(0x15, 0, stranger, 4000000),
  utxo(0x16, 0, ownEnterprise, 6000000, 25),
  utxo(0x17, 3, ownElsewhere, 3000000),
  utxo(0x18, 0, ownEnterprise, 5000000),
];

function transaction(spendsStranger) {
  const list = [input(0x11, 0), input(0x12, 1), input(0x13, 0)];
  if (spendsStranger) list.push(input(0x15, 0));
  const outs = CSL.TransactionOutputs.new();
  const toScript = CSL.TransactionOutput.new(script, value(3000000, 40));
  toScript.set_plutus_data(CSL.PlutusData.new_integer(CSL.BigInt.from_str('42')));
  outs.add(toScript);
  outs.add(CSL.TransactionOutput.new(own, value(12800000, 60)));
  if (spendsStranger) outs.add(CSL.TransactionOutput.new(stranger, value(4000000)));
  const body = CSL.TransactionBody.new_tx_body(inputs(...list), outs, big(200000));
  body.set_ttl(big(5000));
  body.set_collateral(inputs(input(0x14, 2)));
  body.set_collateral_return(CSL.TransactionOutput.new(own, value(4700000)));
  body.set_total_collateral(big(300000));
  const signers = CSL.Ed25519KeyHashes.new();
  signers.add(keyHash(stake));
  body.set_required_signers(signers);
  body.set_script_data_hash(CSL.ScriptDataHash.from_bytes(Buffer.alloc(32, 0x22)));
  const mint = CSL.Mint.new();
  const minted = CSL.MintAssets.new();
  minted.insert(CSL.AssetName.new(Buffer.from(MINT_NAME, 'hex')), CSL.Int.new_i32(1));
  mint.insert(CSL.ScriptHash.from_hex(MINT_POLICY), minted);
  body.set_mint(mint);
  const certs = CSL.Certificates.new();
  certs.add(CSL.Certificate.new_vote_delegation(CSL.VoteDelegation.new(stakeCredential, CSL.DRep.new_always_abstain())));
  body.set_certs(certs);
  const withdrawals = CSL.Withdrawals.new();
  withdrawals.insert(CSL.RewardAddress.new(1, stakeCredential), big(1500000));
  body.set_withdrawals(withdrawals);
  const metadata = CSL.GeneralTransactionMetadata.new();
  metadata.insert(big(674), CSL.encode_json_str_to_metadatum(JSON.stringify({ msg: ['Swap via a dApp'] }), CSL.MetadataJsonSchema.NoConversions));
  const auxiliary = CSL.AuxiliaryData.new();
  auxiliary.set_metadata(metadata);
  body.set_auxiliary_data_hash(CSL.hash_auxiliary_data(auxiliary));
  const witnesses = CSL.TransactionWitnessSet.new();
  const redeemers = CSL.Redeemers.new();
  redeemers.add(CSL.Redeemer.new(CSL.RedeemerTag.new_spend(), big(2), CSL.PlutusData.new_integer(CSL.BigInt.from_str('0')), CSL.ExUnits.new(big(1000), big(1000))));
  witnesses.set_redeemers(redeemers);
  const tx = CSL.Transaction.new(body, witnesses, auxiliary);
  const id = CSL.FixedTransaction.from_hex(tx.to_hex()).transaction_hash();
  // The wallet's keys: its own address's, its change address's and its
  // stake key, for the required signer, the certificate and the withdrawal.
  const vkeys = CSL.Vkeywitnesses.new();
  for (const key of [payment, change, stake]) vkeys.add(CSL.make_vkey_witness(id, key.to_raw_key()));
  const set = CSL.TransactionWitnessSet.new();
  set.set_vkeys(vkeys);
  const pairs = [];
  for (let i = 0; i < vkeys.len(); i++) {
    const w = vkeys.get(i);
    pairs.push([Buffer.from(w.vkey().public_key().as_bytes()).toString('hex'), w.signature().to_hex()]);
  }
  return { transaction: tx.to_hex(), id: id.to_hex(), witness_set: set.to_hex(), witnesses: pairs };
}

// Spends the wallet's payment key's outputs at addresses the wallet does not
// list, withdraws its rewards and deregisters its stake key, Conway's
// certificate naming the refund or Shelley's leaving it to the ledger, and
// pays it all to another key: 6 + 3 ADA in, 1.5 withdrawn, 2 refunded.
function drain(namesRefund) {
  const outs = CSL.TransactionOutputs.new();
  outs.add(CSL.TransactionOutput.new(stranger, value(12300000, 25)));
  const body = CSL.TransactionBody.new_tx_body(inputs(input(0x16, 0), input(0x17, 3)), outs, big(200000));
  body.set_collateral(inputs(input(0x18, 0)));
  const certs = CSL.Certificates.new();
  certs.add(CSL.Certificate.new_stake_deregistration(namesRefund
    ? CSL.StakeDeregistration.new_with_explicit_refund(stakeCredential, big(2000000))
    : CSL.StakeDeregistration.new(stakeCredential)));
  body.set_certs(certs);
  const withdrawals = CSL.Withdrawals.new();
  withdrawals.insert(CSL.RewardAddress.new(1, stakeCredential), big(1500000));
  body.set_withdrawals(withdrawals);
  const tx = CSL.Transaction.new(body, CSL.TransactionWitnessSet.new());
  const id = CSL.FixedTransaction.from_hex(tx.to_hex()).transaction_hash();
  return { transaction: tx.to_hex(), id: id.to_hex() };
}

function signData(key, address, payload) {
  const headers = MSG.HeaderMap.new();
  headers.set_algorithm_id(MSG.Label.from_algorithm_id(MSG.AlgorithmId.EdDSA));
  headers.set_header(MSG.Label.new_text('address'), MSG.CBORValue.new_bytes(address.to_bytes()));
  const unprotected = MSG.HeaderMap.new();
  unprotected.set_header(MSG.Label.new_text('hashed'), MSG.CBORValue.new_special(MSG.CBORSpecial.new_bool(false)));
  const builder = MSG.COSESign1Builder.new(MSG.Headers.new(MSG.ProtectedHeaderMap.new(headers), unprotected), Buffer.from(payload, 'hex'), false);
  const raw = key.to_raw_key();
  const sign1 = builder.build(raw.sign(builder.make_data_to_sign().to_bytes()).to_bytes());
  const cose = MSG.COSEKey.new(MSG.Label.from_key_type(MSG.KeyType.OKP));
  cose.set_algorithm_id(MSG.Label.from_algorithm_id(MSG.AlgorithmId.EdDSA));
  cose.set_header(MSG.Label.new_int(MSG.Int.new_negative(MSG.BigNum.from_str('1'))), MSG.CBORValue.new_int(MSG.Int.new_i32(6)));
  cose.set_header(MSG.Label.new_int(MSG.Int.new_negative(MSG.BigNum.from_str('2'))), MSG.CBORValue.new_bytes(raw.to_public().as_bytes()));
  return {
    address: Buffer.from(address.to_bytes()).toString('hex'), payload,
    signature: Buffer.from(sign1.to_bytes()).toString('hex'), key: Buffer.from(cose.to_bytes()).toString('hex'),
  };
}

const first = outputs[0];
const unspent = CSL.TransactionUnspentOutput.new(input(0x11, 0), CSL.TransactionOutput.new(own, value(10000000, 100)));

fs.writeFileSync('core/tests/fixtures/cardano-dapp.json', JSON.stringify({
  provenance: '@emurgo/cardano-serialization-lib-nodejs 17.0.0, @emurgo/cardano-message-signing-nodejs 1.1.0, bip39 3.1.0',
  phrase: PHRASE,
  own: own.to_bech32(),
  second: second.to_bech32(),
  stranger: stranger.to_bech32(),
  own_enterprise: ownEnterprise.to_bech32(),
  own_elsewhere: ownElsewhere.to_bech32(),
  script: script.to_bech32(),
  reward: reward.to_bech32(),
  reward_hex: Buffer.from(reward.to_bytes()).toString('hex'),
  own_hex: Buffer.from(own.to_bytes()).toString('hex'),
  token: { policy: TOKEN_POLICY, name: TOKEN_NAME },
  mint: { policy: MINT_POLICY, name: MINT_NAME },
  outputs,
  dapp: transaction(false),
  with_stranger: transaction(true),
  drain: drain(true),
  drain_shelley: drain(false),
  unspent_output: { utxo: first, cbor: unspent.to_hex() },
  balance: value(10000000, 100).to_hex(),
  sign_data: [
    signData(payment, own, Buffer.from('Sign in to the dApp').toString('hex')),
    signData(payment, own, 'ff00fe'),
    signData(stake, reward, 'deadbeef'),
  ],
}, null, 2) + '\n');
