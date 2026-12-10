// Babylon phase-2 BTC staking from Babylon's own btc-staking-ts, for
// core/tests/fixtures/babylon-staking.json.
// node tests/vectors/generate-babylon-staking-vectors.cjs [--capture]
//
// Each case drives btc-staking-ts's BabylonBtcStakingManager through a stake
// the way Babylon's staking dashboard does: the staking transaction, its
// unbonding transaction, both slashing transactions and the staker's
// script-path signatures on them, the proof of possession and
// MsgCreateBTCDelegation; then the staking transaction signed, the unbonding
// transaction with the covenant's signatures, and the withdrawals from an
// unbonding, an expired stake and a slashing. The wallet the manager asks to
// sign is played by independent libraries: bitcoinjs-lib 6.1.7 signs the
// PSBTs (its Schnorr signatures pass no auxiliary randomness, so they are
// deterministic and compared byte for byte), bip322-js signs the BIP-322
// proof of possession, and CosmJS signs the Babylon Genesis transaction
// carrying the message. bip322-js's Taproot signature carries auxiliary
// randomness, so a Taproot case's proof of possession, and the message and
// transaction that carry it, change on every run. The stakers are native
// SegWit and Taproot addresses of the abandon phrase, at accounts 0 and 1:
// the only ones that stake, since a legacy or nested SegWit input's
// signature is part of the staking transaction's id, so the transaction
// Babylon registered would not be the one that confirms.
//
// Two cases stake under the mainnet parameters (version 5 as Babylon Genesis
// gives them) with real finality providers; the covenant's keys are not ours,
// so their unbonding stops at the staker's signature. Two stake under
// synthetic parameters whose committee keys are derived here, so their
// unbonding is signed by a quorum and finished, and whose timelocks and
// slashing scripts exercise other encodings.
//
// `--capture` reads, read-only, from a Babylon Genesis REST node: the mainnet
// parameters, one pinned delegation with its covenant signatures, a page of
// finality providers and of the active set, and the light client's tip.
// Without it the captured section of the existing fixture is reused, so the
// rest regenerates offline. Either way btc-staking-ts rebuilds the pinned
// delegation's staking output, unbonding and slashing transactions and the
// generator checks them, and every captured signature, against the chain's.
//
// btc-staking-ts 2.8.6 takes bitcoinjs-lib 6.1.7 as a peer, beside the 7.0.2
// the other generators load, so the two live in the `babylon` workspace of
// this install and are loaded from there.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const { createRequire } = require('node:module');

const babylonRequire = createRequire(path.join(__dirname, 'babylon', 'package.json'));
const stakingTs = babylonRequire('@babylonlabs-io/btc-staking-ts');
const bitcoin = babylonRequire('bitcoinjs-lib');
const { ECPairFactory } = babylonRequire('ecpair');
const ecc = require('tiny-secp256k1');
const bip39 = require('bip39');
const { BIP32Factory } = require('bip32');
const { Signer: Bip322Signer, Verifier: Bip322Verifier } = require('bip322-js');
const { btcstakingtx, btcstakingpop } = require('@babylonlabs-io/babylon-proto-ts');
const { DirectSecp256k1HdWallet, makeAuthInfoBytes, makeSignDoc, makeSignBytes, encodePubkey } = require('@cosmjs/proto-signing');
const { stringToPath, sha256 } = require('@cosmjs/crypto');
const { toHex, fromBase64 } = require('@cosmjs/encoding');
const { TxBody, TxRaw } = require('cosmjs-types/cosmos/tx/v1beta1/tx');
const { PubKey } = require('cosmjs-types/cosmos/crypto/secp256k1/keys');

const FIXTURE = path.join(__dirname, '..', '..', 'core', 'tests', 'fixtures', 'babylon-staking.json');
const MNEMONIC = 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about';
const REST = 'https://babylon-rest.publicnode.com';
// An active mainnet delegation under parameters version 5 whose unbonding
// the covenant signed with seven of nine keys, one more than its quorum.
const PINNED_DELEGATION = 'c051e2a63ebc444a9304ff0c6331e0b49de384d09ca048eecce6c4d57930eafd';
const BABYLON_CHAIN_ID = 'bbn-1';

stakingTs.initBTCCurve();
const network = bitcoin.networks.bitcoin;
const ECPair = ECPairFactory(ecc);
const bip32 = BIP32Factory(ecc);
const seed = bip39.mnemonicToSeedSync(MNEMONIC);
const root = bip32.fromSeed(seed);
const hex = (bytes) => Buffer.from(bytes).toString('hex');
const xOnly = (pubkey) => Buffer.from(pubkey).subarray(1, 33);
const tagged = (label) => crypto.createHash('sha256').update(label).digest();
const SIGHASH_DEFAULT = 0x00;

// Spectra's native SegWit and Taproot derivation profiles, receive address 0.
const PROFILES = {
  nativeSegWit: { purpose: 84, payment: (pubkey) => bitcoin.payments.p2wpkh({ pubkey, network }) },
  taproot: { purpose: 86, payment: (pubkey) => bitcoin.payments.p2tr({ internalPubkey: xOnly(pubkey), network }) },
};

function staker(profile, account) {
  const { purpose, payment } = PROFILES[profile];
  const keyPath = `m/${purpose}'/0'/${account}'/0/0`;
  const node = root.derivePath(keyPath);
  const pair = ECPair.fromPrivateKey(Buffer.from(node.privateKey), { network });
  const pay = payment(pair.publicKey);
  return {
    profile,
    path: keyPath,
    pair,
    payment: pay,
    info: { address: pay.address, publicKeyNoCoordHex: hex(xOnly(pair.publicKey)) },
  };
}

// The committee and finality provider of the synthetic parameters, whose
// keys are derived from labels so their signatures can be made here.
const syntheticPair = (label) => ECPair.fromPrivateKey(tagged(`spectra babylon ${label}`), { network });
const COVENANTS = [0, 1, 2, 3, 4].map((i) => syntheticPair(`covenant ${i}`));
const SYNTHETIC_FP = syntheticPair('finality provider');

function versioned(chainParams, version) {
  return {
    version,
    btcActivationHeight: chainParams.btc_activation_height,
    covenantNoCoordPks: chainParams.covenant_pks,
    covenantQuorum: chainParams.covenant_quorum,
    unbondingTime: chainParams.unbonding_time_blocks,
    unbondingFeeSat: Number(chainParams.unbonding_fee_sat),
    minStakingAmountSat: Number(chainParams.min_staking_value_sat),
    maxStakingAmountSat: Number(chainParams.max_staking_value_sat),
    minStakingTimeBlocks: chainParams.min_staking_time_blocks,
    maxStakingTimeBlocks: chainParams.max_staking_time_blocks,
    slashing: {
      slashingPkScriptHex: hex(Buffer.from(chainParams.slashing_pk_script, 'base64')),
      slashingRate: parseFloat(chainParams.slashing_rate),
      minSlashingTxFeeSat: Number(chainParams.min_slashing_tx_fee_sat),
    },
  };
}

// Synthetic parameters, written as Babylon Genesis's REST node writes its
// own: one set slashing to a P2WPKH script under a 2-of-3 committee, the
// other burning to OP_RETURN under 3-of-5.
const SYNTHETIC = {
  s1: {
    covenant_pks: COVENANTS.slice(0, 3).map((pair) => hex(xOnly(pair.publicKey))),
    covenant_quorum: 2,
    min_staking_value_sat: '10000',
    max_staking_value_sat: '10000000000',
    min_staking_time_blocks: 16,
    max_staking_time_blocks: 65535,
    slashing_pk_script: bitcoin.payments.p2wpkh({ pubkey: syntheticPair('slashing').publicKey, network }).output.toString('base64'),
    min_slashing_tx_fee_sat: '1000',
    slashing_rate: '0.100000000000000000',
    unbonding_time_blocks: 128,
    unbonding_fee_sat: '2000',
    min_commission_rate: '0.030000000000000000',
    delegation_creation_base_gas_fee: '1000000',
    allow_list_expiration_height: '0',
    btc_activation_height: 100,
  },
  s2: {
    covenant_pks: COVENANTS.map((pair) => hex(xOnly(pair.publicKey))),
    covenant_quorum: 3,
    min_staking_value_sat: '50000',
    max_staking_value_sat: '10000000000',
    min_staking_time_blocks: 1000,
    max_staking_time_blocks: 64000,
    slashing_pk_script: Buffer.from('6a07626162796c6f6e', 'hex').toString('base64'),
    min_slashing_tx_fee_sat: '5000',
    slashing_rate: '0.001500000000000000',
    unbonding_time_blocks: 17,
    unbonding_fee_sat: '3000',
    min_commission_rate: '0.050000000000000000',
    delegation_creation_base_gas_fee: '1095000',
    allow_list_expiration_height: '12',
    btc_activation_height: 200,
  },
};

// A previous transaction paying `script` `value` at output `vout`, so a coin
// has the transaction btc-staking-ts reads for a P2PKH or P2SH input.
function previous(label, script, value, vout) {
  const tx = new bitcoin.Transaction();
  tx.version = 2;
  tx.addInput(tagged(`spectra babylon funding ${label}`), 0, 0xfffffffd);
  for (let i = 0; i < vout; i++) {
    tx.addOutput(bitcoin.payments.p2wpkh({ pubkey: syntheticPair(`other ${label} ${i}`).publicKey, network }).output, 10000);
  }
  tx.addOutput(script, value);
  return tx;
}

function coins(who, label, values) {
  return values.map((value, i) => {
    const tx = previous(`${label} ${i}`, who.payment.output, value, i % 2);
    const utxo = { txid: tx.getId(), vout: i % 2, value, scriptPubKey: hex(who.payment.output), rawTxHex: tx.toHex() };
    return utxo;
  });
}

// The wallet btc-staking-ts asks to sign: it signs every input it can with
// the staker's key and finalizes, as a browser wallet does, and keeps each
// PSBT it was handed by the action the manager names.
function wallet(who, seen) {
  const tweaked = who.pair.tweak(bitcoin.crypto.taggedHash('TapTweak', xOnly(who.pair.publicKey)));
  return {
    async signPsbt(psbtHex, options) {
      seen.push({ action: options.action.name, psbt: psbtHex });
      const psbt = bitcoin.Psbt.fromHex(psbtHex, { network });
      psbt.data.inputs.forEach((input, i) => {
        if (input.tapLeafScript && input.tapLeafScript.length) psbt.signTaprootInput(i, who.pair);
        else if (input.tapInternalKey) psbt.signInput(i, tweaked);
        else psbt.signInput(i, who.pair);
      });
      psbt.finalizeAllInputs();
      return psbt.toHex();
    },
    async signMessage(message, type) {
      if (type !== 'bip322-simple') throw new Error(`${who.profile}: asked for a ${type} signature`);
      return Bip322Signer.sign(who.pair.toWIF(), who.info.address, message);
    },
    async getTransactionHex() {
      throw new Error('no case expands a stake');
    },
  };
}

// The Babylon Genesis account and the terms of the transaction carrying the
// delegation message, which CosmJS signs in SIGN_MODE_DIRECT.
async function babylonAccount(account) {
  const derivationPath = `m/44'/118'/${account}'/0/0`;
  const signer = await DirectSecp256k1HdWallet.fromMnemonic(MNEMONIC, { prefix: 'bbn', hdPaths: [stringToPath(derivationPath)] });
  const [{ address, pubkey }] = await signer.getAccounts();
  return { derivationPath, signer, address, pubkey };
}

async function signBabylon(account, terms, msg) {
  const value = btcstakingtx.MsgCreateBTCDelegation.encode(msg.value).finish();
  const bodyBytes = TxBody.encode(TxBody.fromPartial({
    messages: [{ typeUrl: msg.typeUrl, value }],
    memo: terms.memo,
  })).finish();
  const pubkey = encodePubkey({ type: 'tendermint/PubKeySecp256k1', value: Buffer.from(account.pubkey).toString('base64') });
  const authInfoBytes = makeAuthInfoBytes(
    [{ pubkey, sequence: BigInt(terms.sequence) }],
    [{ denom: 'ubbn', amount: terms.fee }],
    terms.gas_limit,
  );
  const signDoc = makeSignDoc(bodyBytes, authInfoBytes, BABYLON_CHAIN_ID, terms.account_number);
  const { signature } = await account.signer.signDirect(account.address, signDoc);
  const txRaw = TxRaw.encode(TxRaw.fromPartial({
    bodyBytes, authInfoBytes, signatures: [fromBase64(signature.signature)],
  })).finish();
  return {
    type_url: msg.typeUrl,
    msg: hex(value),
    body_bytes: hex(bodyBytes),
    auth_info_bytes: hex(authInfoBytes),
    sign_bytes: hex(makeSignBytes(signDoc)),
    signature: hex(fromBase64(signature.signature)),
    tx_raw: hex(txRaw),
    tx_hash: toHex(sha256(txRaw)).toUpperCase(),
  };
}

// The scripts, leaves and outputs of a stake, as btc-staking-ts builds them.
function anatomy(who, params, fps, stakingTime) {
  const stake = new stakingTs.Staking(network, who.info, params, fps, stakingTime);
  const scripts = stake.buildScripts();
  const leaf = (script) => hex(bitcoin.crypto.taggedHash('TapLeaf', Buffer.concat([Buffer.from([0xc0]), varSlice(script)])));
  const control = (scriptTree, script) => hex(bitcoin.payments.p2tr({
    internalPubkey: INTERNAL_KEY, scriptTree, redeem: { output: script, redeemVersion: 0xc0 }, network,
  }).witness.slice(-1)[0]);
  const stakingTree = [{ output: scripts.slashingScript }, [{ output: scripts.unbondingScript }, { output: scripts.timelockScript }]];
  const unbondingTree = [{ output: scripts.slashingScript }, { output: scripts.unbondingTimelockScript }];
  const slashingTree = { output: scripts.unbondingTimelockScript };
  const output = (scriptTree) => {
    const p2tr = bitcoin.payments.p2tr({ internalPubkey: INTERNAL_KEY, scriptTree, network });
    return { address: p2tr.address, script_pubkey: hex(p2tr.output) };
  };
  return {
    stake,
    fixture: {
      scripts: {
        timelock: hex(scripts.timelockScript),
        unbonding: hex(scripts.unbondingScript),
        slashing: hex(scripts.slashingScript),
        unbonding_timelock: hex(scripts.unbondingTimelockScript),
      },
      leaf_hashes: {
        timelock: leaf(scripts.timelockScript),
        unbonding: leaf(scripts.unbondingScript),
        slashing: leaf(scripts.slashingScript),
        unbonding_timelock: leaf(scripts.unbondingTimelockScript),
      },
      staking_output: {
        ...output(stakingTree),
        control_blocks: {
          timelock: control(stakingTree, scripts.timelockScript),
          unbonding: control(stakingTree, scripts.unbondingScript),
          slashing: control(stakingTree, scripts.slashingScript),
        },
      },
      unbonding_output: {
        ...output(unbondingTree),
        control_blocks: {
          unbonding_timelock: control(unbondingTree, scripts.unbondingTimelockScript),
          slashing: control(unbondingTree, scripts.slashingScript),
        },
      },
      slashing_change_output: {
        ...output(slashingTree),
        control_blocks: { unbonding_timelock: control(slashingTree, scripts.unbondingTimelockScript) },
      },
    },
  };
}

const INTERNAL_KEY = Buffer.from('50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0', 'hex');

function varSlice(bytes) {
  const length = bytes.length;
  const prefix = length < 0xfd ? Buffer.from([length]) : Buffer.from([0xfd, length & 0xff, length >> 8]);
  return Buffer.concat([prefix, bytes]);
}

// The BIP-341 script-path sighash of a transaction's only input, spending
// `prevout` through the leaf `script`.
function leafSighash(tx, prevout, script) {
  const leafHash = bitcoin.crypto.taggedHash('TapLeaf', Buffer.concat([Buffer.from([0xc0]), varSlice(script)]));
  return tx.hashForWitnessV1(0, [prevout.script], [prevout.value], SIGHASH_DEFAULT, leafHash);
}

const psbtTx = (psbt) => bitcoin.Transaction.fromBuffer(psbt.data.globalMap.unsignedTx.toBuffer());

const unsignedTx = (tx) => {
  const copy = tx.clone();
  copy.ins.forEach((input) => { input.script = Buffer.alloc(0); input.witness = []; });
  return copy;
};

function verifyPop(who, message, popSig) {
  if (popSig.type !== 'BIP322') throw new Error(`${who.profile}: a ${popSig.type} proof of possession`);
  if (!Bip322Verifier.verifySignature(who.info.address, message, popSig.wallet_signature)) throw new Error(`${who.profile}: BIP-322 proof of possession does not verify`);
}

async function runCase(spec, paramSets) {
  const who = staker(spec.profile, spec.account);
  const params = paramSets[spec.params];
  const seen = [];
  const messages = [];
  const account = await babylonAccount(spec.babylon_account);
  const btcWallet = wallet(who, seen);
  const signMessage = btcWallet.signMessage;
  btcWallet.signMessage = async (message, type) => {
    const signature = await signMessage(message, type);
    messages.push({ message, type, signature });
    return signature;
  };
  let signedBabylon;
  const manager = new stakingTs.BabylonBtcStakingManager(network, [params], btcWallet, {
    async signTransaction(msg) {
      signedBabylon = await signBabylon(account, spec.babylon, msg);
      return Buffer.from(signedBabylon.tx_raw, 'hex');
    },
  });
  const funding = coins(who, spec.name, spec.coins);
  const input = { finalityProviderPksNoCoordHex: spec.finality_providers, stakingAmountSat: spec.amount_sat, stakingTimelock: spec.staking_time };
  const tip = params.btcActivationHeight + 10;
  const fee = manager.estimateBtcStakingFee(who.info, tip, input, funding, spec.fee_rate);
  const { stakingTx } = await manager.preStakeRegistrationBabylonTransaction(who.info, input, tip, funding, spec.fee_rate, account.address);
  const msg = btcstakingtx.MsgCreateBTCDelegation.decode(Buffer.from(signedBabylon.msg, 'hex'));
  const { stake, fixture: anatomyFixture } = anatomy(who, params, spec.finality_providers, spec.staking_time);
  const signedStaking = await manager.createSignedBtcStakingTransaction(who.info, input, stakingTx, funding, params.version);
  const { transaction: unbondingTx } = stake.createUnbondingTransaction(stakingTx);
  if (hex(unbondingTx.toBuffer()) !== hex(msg.unbondingTx)) throw new Error(`${spec.name}: unbonding transaction differs from the message's`);
  const slashingTx = bitcoin.Transaction.fromBuffer(Buffer.from(msg.slashingTx));
  const unbondingSlashingTx = bitcoin.Transaction.fromBuffer(Buffer.from(msg.unbondingSlashingTx));
  const stakingOut = stakingTx.outs[0];
  const scripts = stake.buildScripts();
  const slashingSighash = leafSighash(slashingTx, stakingOut, scripts.slashingScript);
  const unbondingSlashingSighash = leafSighash(unbondingSlashingTx, unbondingTx.outs[0], scripts.slashingScript);
  const stakerXOnly = xOnly(who.pair.publicKey);
  for (const [sighash, sig] of [[slashingSighash, msg.delegatorSlashingSig], [unbondingSlashingSighash, msg.delegatorUnbondingSlashingSig]]) {
    if (!ecc.verifySchnorr(sighash, stakerXOnly, sig)) throw new Error(`${spec.name}: a slashing signature does not verify`);
  }

  // Proof of possession: the message the wallet signed and the bytes the
  // message carries for it.
  const [popMessage] = messages;
  const popType = btcstakingpop.BTCSigType[msg.pop.btcSigType];
  const pop = { type: popType, message: popMessage.message, wallet_signature: popMessage.signature, btc_sig: hex(msg.pop.btcSig) };
  verifyPop(who, popMessage.message, pop);

  // Unbonding: the staker's signature, then, where the committee's keys are
  // ours, a quorum's signatures and the finished transaction.
  const unbondingSighash = leafSighash(unbondingTx, stakingOut, scripts.unbondingScript);
  const { transaction: partialUnbonding } = await manager.createPartialSignedBtcUnbondingTransaction(who.info, input, params.version, stakingTx);
  const unbonding = {
    tx: hex(unbondingTx.toBuffer()),
    txid: unbondingTx.getId(),
    fee_sat: params.unbondingFeeSat,
    sighash: hex(unbondingSighash),
    staker_signature: hex(partialUnbonding.ins[0].witness[0]),
  };
  if (spec.covenant_signers) {
    const covenantSignatures = spec.covenant_signers.map((i) => ({
      btcPkHex: hex(xOnly(COVENANTS[i].publicKey)),
      sigHex: hex(COVENANTS[i].signSchnorr(unbondingSighash)),
    }));
    const { transaction: signedUnbonding } = await manager.createSignedBtcUnbondingTransaction(
      who.info, input, params.version, stakingTx, unbondingTx, covenantSignatures,
    );
    unbonding.covenant_signatures = covenantSignatures.map((s) => ({ pk: s.btcPkHex, sig: s.sigHex }));
    unbonding.signed_tx = signedUnbonding.toHex();
  }

  // Withdrawals: from the unbonding output once its timelock has passed, from
  // the staking output once the stake has expired, and from the change a
  // slashing leaves the staker.
  const withdrawals = {};
  for (const [kind, run] of [
    ['early_unbonded', () => manager.createSignedBtcWithdrawEarlyUnbondedTransaction(who.info, input, params.version, unbondingTx, spec.withdraw_fee_rate)],
    ['staking_expired', () => manager.createSignedBtcWithdrawStakingExpiredTransaction(who.info, input, params.version, stakingTx, spec.withdraw_fee_rate)],
    ['slashing', () => manager.createSignedBtcWithdrawSlashingTransaction(who.info, input, params.version, slashingTx, spec.withdraw_fee_rate)],
  ]) {
    const { transaction, fee: withdrawFee } = await run();
    const spent = transaction.ins[0];
    const source = { early_unbonded: unbondingTx, staking_expired: stakingTx, slashing: slashingTx }[kind];
    const leafScript = kind === 'staking_expired' ? scripts.timelockScript : scripts.unbondingTimelockScript;
    withdrawals[kind] = {
      fee_rate: spec.withdraw_fee_rate,
      fee_sat: withdrawFee,
      sequence: spent.sequence,
      sighash: hex(leafSighash(unsignedTx(transaction), source.outs[spent.index], leafScript)),
      signed_tx: transaction.toHex(),
      txid: transaction.getId(),
    };
  }

  const psbtFor = (action) => seen.filter((s) => s.action === action).map((s) => s.psbt);
  return {
    name: spec.name,
    params: spec.params,
    profile: who.profile,
    derivation_path: who.path,
    staker_address: who.info.address,
    staker_public_key: hex(who.pair.publicKey),
    staker_btc_pk: who.info.publicKeyNoCoordHex,
    finality_providers: spec.finality_providers,
    staking_time: spec.staking_time,
    amount_sat: spec.amount_sat,
    ...anatomyFixture,
    staking: {
      fee_rate: spec.fee_rate,
      fee_sat: fee,
      coins: funding.map((utxo) => ({
        txid: utxo.txid,
        vout: utxo.vout,
        value: utxo.value,
        script_pubkey: utxo.scriptPubKey,
        raw_tx: utxo.rawTxHex,
      })),
      selected: stakingTx.ins.map((txIn) => `${Buffer.from(txIn.hash).reverse().toString('hex')}:${txIn.index}`),
      unsigned_tx: hex(stakingTx.toBuffer()),
      txid: stakingTx.getId(),
      psbt: psbtFor('sign-btc-staking-transaction')[0],
      signed_tx: signedStaking.toHex(),
    },
    slashing: {
      tx: hex(msg.slashingTx),
      sighash: hex(slashingSighash),
      staker_signature: hex(msg.delegatorSlashingSig),
      psbt: psbtFor('sign-btc-slashing-transaction')[0],
    },
    unbonding_slashing: {
      tx: hex(msg.unbondingSlashingTx),
      sighash: hex(unbondingSlashingSighash),
      staker_signature: hex(msg.delegatorUnbondingSlashingSig),
      psbt: psbtFor('sign-btc-unbonding-slashing-transaction')[0],
    },
    unbonding,
    withdrawals,
    pop,
    babylon: {
      derivation_path: account.derivationPath,
      address: account.address,
      public_key: hex(account.pubkey),
      chain_id: BABYLON_CHAIN_ID,
      ...spec.babylon,
      unbonding_value: Number(msg.unbondingValue),
      ...signedBabylon,
    },
  };
}

async function getJson(route) {
  const response = await fetch(`${REST}${route}`);
  if (!response.ok) throw new Error(`${route}: HTTP ${response.status}`);
  return response.json();
}

async function capture() {
  const tip = await getJson('/babylon/btclightclient/v1/tip');
  const params = await getJson('/babylon/btcstaking/v1/params/5');
  const { btc_delegation: delegation } = await getJson(`/babylon/btcstaking/v1/btc_delegation/${PINNED_DELEGATION}`);
  const providers = await getJson('/babylon/btcstaking/v1/finality_providers?pagination.limit=3');
  const latest = await getJson('/cosmos/base/tendermint/v1beta1/blocks/latest');
  const height = Number(latest.block.header.height) - 10;
  const activeSet = await getJson(`/babylon/finality/v1/finality_providers/${height}?pagination.limit=3`);
  return {
    source: REST,
    captured_on: new Date().toISOString().slice(0, 10),
    chain_id: BABYLON_CHAIN_ID,
    btc_tip: tip.header,
    params_version: 5,
    params: params.params,
    delegation,
    finality_providers: providers.finality_providers,
    active_set_height: height,
    active_set: activeSet.finality_providers,
  };
}

// btc-staking-ts rebuilds the pinned delegation from its keys and the
// parameters it was made under, and every signature the chain holds for it is
// checked against the sighash of what was rebuilt.
function checkCaptured(captured) {
  const d = captured.delegation;
  const params = versioned(captured.params, captured.params_version);
  const stakingTx = bitcoin.Transaction.fromHex(d.staking_tx_hex);
  if (stakingTx.getId() !== PINNED_DELEGATION) throw new Error('pinned staking transaction differs');
  // The staker's address does not enter the scripts; any valid one will do.
  const info = { address: staker('nativeSegWit', 0).info.address, publicKeyNoCoordHex: d.btc_pk };
  const stake = new stakingTs.Staking(network, info, params, d.fp_btc_pk_list, d.staking_time);
  const scripts = stake.buildScripts();
  const outputAddress = bitcoin.payments.p2tr({
    internalPubkey: INTERNAL_KEY,
    scriptTree: [{ output: scripts.slashingScript }, [{ output: scripts.unbondingScript }, { output: scripts.timelockScript }]],
    network,
  }).address;
  const stakingOutput = stakingTx.outs[d.staking_output_idx];
  if (bitcoin.address.fromOutputScript(stakingOutput.script, network) !== outputAddress) throw new Error('captured staking output differs from the rebuilt one');
  const { transaction: unbondingTx } = stake.createUnbondingTransaction(stakingTx);
  if (unbondingTx.toHex() !== d.undelegation_response.unbonding_tx_hex) throw new Error('captured unbonding transaction differs from the rebuilt one');
  const slashing = psbtTx(stake.createStakingOutputSlashingPsbt(stakingTx).psbt);
  if (slashing.toHex() !== d.slashing_tx_hex) throw new Error('captured slashing transaction differs from the rebuilt one');
  const unbondingSlashing = psbtTx(stake.createUnbondingOutputSlashingPsbt(unbondingTx).psbt);
  if (unbondingSlashing.toHex() !== d.undelegation_response.slashing_tx_hex) throw new Error('captured unbonding slashing transaction differs from the rebuilt one');
  const slashingSighash = leafSighash(slashing, stakingOutput, scripts.slashingScript);
  const unbondingSighash = leafSighash(unbondingTx, stakingOutput, scripts.unbondingScript);
  const unbondingSlashingSighash = leafSighash(unbondingSlashing, unbondingTx.outs[0], scripts.slashingScript);
  const check = (sighash, pk, sig, what) => {
    if (!ecc.verifySchnorr(sighash, Buffer.from(pk, 'hex'), Buffer.from(sig, 'hex'))) throw new Error(`captured ${what} does not verify`);
  };
  check(slashingSighash, d.btc_pk, d.delegator_slash_sig_hex, 'delegator slashing signature');
  check(unbondingSlashingSighash, d.btc_pk, d.undelegation_response.delegator_slashing_sig_hex, 'delegator unbonding slashing signature');
  for (const { pk, sig } of d.undelegation_response.covenant_unbonding_sig_list) {
    check(unbondingSighash, pk, Buffer.from(sig, 'base64').toString('hex'), `covenant ${pk} unbonding signature`);
  }
  return {
    scripts: {
      timelock: hex(scripts.timelockScript),
      unbonding: hex(scripts.unbondingScript),
      slashing: hex(scripts.slashingScript),
      unbonding_timelock: hex(scripts.unbondingTimelockScript),
    },
    staking_output_address: outputAddress,
    sighashes: {
      slashing: hex(slashingSighash),
      unbonding: hex(unbondingSighash),
      unbonding_slashing: hex(unbondingSlashingSighash),
    },
  };
}

// Relative timelocks as the timelock leaf pushes them: 1 to 16 as OP_1 to
// OP_16, larger values as minimal script numbers, 0x80 and up with a sign
// byte.
function timelockScripts() {
  const key = Buffer.from(staker('nativeSegWit', 0).info.publicKeyNoCoordHex, 'hex');
  const fp = xOnly(SYNTHETIC_FP.publicKey);
  const data = new stakingTs.StakingScriptData(key, [fp], COVENANTS.slice(0, 3).map((p) => xOnly(p.publicKey)), 2, 1000, 100);
  return [1, 2, 16, 17, 127, 128, 255, 256, 1008, 32767, 32768, 64000, 65535].map((blocks) => ({
    blocks, staker_btc_pk: hex(key), script: hex(data.buildTimelockScript(blocks)),
  }));
}

async function main() {
  const previousFixture = fs.existsSync(FIXTURE) ? JSON.parse(fs.readFileSync(FIXTURE, 'utf8')) : null;
  let captured;
  if (process.argv.includes('--capture')) captured = await capture();
  else if (previousFixture && previousFixture.captured) captured = previousFixture.captured;
  else throw new Error('no captured mainnet section: run with --capture');
  const capturedChecks = checkCaptured(captured);

  const paramSets = {
    mainnet_v5: versioned(captured.params, 5),
    s1: versioned(SYNTHETIC.s1, 0),
    s2: versioned(SYNTHETIC.s2, 1),
  };
  const providers = captured.finality_providers.map((fp) => fp.btc_pk);
  const syntheticFp = hex(xOnly(SYNTHETIC_FP.publicKey));
  const specs = [
    {
      name: 'native segwit, mainnet parameters',
      profile: 'nativeSegWit', account: 0, params: 'mainnet_v5', finality_providers: [providers[0]],
      staking_time: 64000, amount_sat: 500000, fee_rate: 3, coins: [300000, 250000, 1000], withdraw_fee_rate: 4,
      babylon_account: 0,
      babylon: { account_number: 418219, sequence: 7, gas_limit: 1400000, fee: '2800', memo: '' },
    },
    {
      name: 'taproot, mainnet parameters, low fee rate',
      profile: 'taproot', account: 0, params: 'mainnet_v5', finality_providers: [providers[1]],
      staking_time: 64000, amount_sat: 12345678, fee_rate: 2, coins: [10000000, 2500000, 600000], withdraw_fee_rate: 1,
      babylon_account: 0,
      babylon: { account_number: 418219, sequence: 8, gas_limit: 1500000, fee: '3000', memo: '' },
    },
    {
      name: 'taproot account 1, synthetic parameters slashing to P2WPKH',
      profile: 'taproot', account: 1, params: 's1', finality_providers: [syntheticFp],
      staking_time: 16, amount_sat: 1234567, fee_rate: 7, coins: [2000000], withdraw_fee_rate: 9,
      babylon_account: 1, covenant_signers: [2, 0],
      babylon: { account_number: 0, sequence: 0, gas_limit: 1250000, fee: '2500', memo: 'spectra' },
    },
    {
      name: 'native segwit account 1, synthetic parameters burning to OP_RETURN',
      profile: 'nativeSegWit', account: 1, params: 's2', finality_providers: [syntheticFp],
      staking_time: 32768, amount_sat: 1000001, fee_rate: 1, coins: [600000, 500000], withdraw_fee_rate: 2,
      babylon_account: 1, covenant_signers: [4, 1, 3, 0],
      babylon: { account_number: 52, sequence: 3, gas_limit: 1300000, fee: '2600', memo: '' },
    },
  ];
  const cases = [];
  for (const spec of specs) cases.push(await runCase(spec, paramSets));

  const fixture = {
    provenance: '@babylonlabs-io/btc-staking-ts 2.8.6 (BabylonBtcStakingManager), bitcoinjs-lib 6.1.7, ecpair 2.1.0, tiny-secp256k1 2.2.4, bip322-js 2.0.0, @babylonlabs-io/babylon-proto-ts 1.22.1, @cosmjs/proto-signing 0.39.0; captured section read from a Babylon Genesis REST node',
    phrase: MNEMONIC,
    network: 'bitcoin',
    internal_key: hex(INTERNAL_KEY),
    params: {
      mainnet_v5: captured.params,
      s1: SYNTHETIC.s1,
      s2: SYNTHETIC.s2,
    },
    covenant_keys: COVENANTS.map((pair) => ({ public_key: hex(xOnly(pair.publicKey)), private_key: hex(pair.privateKey) })),
    synthetic_finality_provider: syntheticFp,
    timelock_scripts: timelockScripts(),
    cases,
    captured,
    captured_rebuilt: capturedChecks,
  };
  fs.writeFileSync(FIXTURE, `${JSON.stringify(fixture, null, 2)}\n`);
  console.log(`wrote ${path.relative(process.cwd(), FIXTURE)}: ${cases.length} cases`);
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
