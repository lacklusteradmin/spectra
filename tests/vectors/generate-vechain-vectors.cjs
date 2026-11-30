// Independent VeChainThor references from @vechain/sdk-core: phrase accounts
// along VeWorld's and Sync2's path, dynamic-fee (VIP-251, type 0x51)
// transfers of VET, VTHO and another VIP-180 token built, hashed, signed and
// identified on mainnet and, under its own chain tag, on the testnet, and
// transactions as each network's node served them
// (`GET /transactions/{id}?raw=true`, mainnet's 2026-11-24, the testnet's
// 2026-11-30), decoded by the SDK.
// node tests/vectors/generate-vechain-vectors.cjs
const fs = require('node:fs');
const {
  ABIContract, Address, Clause, HDKey, Hex, Transaction, VET, VIP180_ABI, VTHO, networkInfo,
} = require('@vechain/sdk-core');

const MNEMONIC = 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about';
const WORDS = MNEMONIC.split(' ');
// Each network's genesis id's last byte, as the SDK names them.
const CHAIN_TAGS = { vechain: networkInfo.mainnet.chainTag, 'vechain-testnet': networkInfo.testnet.chainTag };
if (CHAIN_TAGS.vechain !== 0x4a || CHAIN_TAGS['vechain-testnet'] !== 0x27) throw new Error('chain tags');

const hex = (bytes) => Buffer.from(bytes).toString('hex');

function account(index) {
  const path = `m/44'/818'/0'/0/${index}`;
  const key = HDKey.fromMnemonic(WORDS, path);
  return {
    index,
    path,
    private_key: hex(key.privateKey),
    public_key: hex(key.publicKey),
    address: Address.ofPublicKey(key.publicKey).toString(),
  };
}

const quantity = (value) => '0x' + BigInt(value).toString(16);

// What a clause transfers: VET to its address, or a VIP-180 token's
// `transfer(recipient, amount)`.
function transferOf(clause) {
  if (clause.data === '0x') {
    return { token: null, recipient: clause.to.toLowerCase(), amount: BigInt(clause.value).toString() };
  }
  if (!clause.data.startsWith('0xa9059cbb') || clause.data.length !== 2 + 8 + 128 || BigInt(clause.value) !== 0n) {
    throw new Error('not a transfer');
  }
  return {
    token: clause.to.toLowerCase(),
    recipient: '0x' + clause.data.slice(34, 74),
    amount: BigInt('0x' + clause.data.slice(74)).toString(),
  };
}

function transfer(name, from, clause, terms, chain = 'vechain') {
  const body = {
    chainTag: CHAIN_TAGS[chain],
    blockRef: terms.block_ref,
    expiration: terms.expiration,
    clauses: [clause],
    maxPriorityFeePerGas: quantity(terms.max_priority_fee_per_gas),
    maxFeePerGas: quantity(terms.max_fee_per_gas),
    gas: terms.gas,
    dependsOn: null,
    nonce: quantity(terms.nonce),
  };
  const unsigned = Transaction.of(body);
  const signed = unsigned.sign(Buffer.from(from.private_key, 'hex'));
  if (signed.origin.toString() !== from.address) throw new Error(`${name}: origin`);
  return {
    name,
    chain,
    chain_tag: CHAIN_TAGS[chain],
    private_key: from.private_key,
    sender: from.address,
    ...transferOf(clause),
    to: clause.to,
    value: BigInt(clause.value).toString(),
    data: clause.data,
    ...terms,
    intrinsic_gas: Transaction.intrinsicGas([clause]).wei.toString(),
    unsigned: hex(unsigned.encoded),
    signing_hash: hex(unsigned.getTransactionHash().bytes),
    signature: hex(signed.signature),
    raw: hex(signed.encoded),
    id: signed.id.toString(),
  };
}

// Captured from mainnet.vechain.org and testnet.vechain.org: a VET transfer
// and a VTHO transfer on each.
const CAPTURED = [
  {
    chain: 'vechain',
    id: '0x20939143610e38593cc6a1c251c9211fdac13d84a019e007df4b5f9f66782d65',
    origin: '0x5f7a231df8b27159dd5e4599bafb102f8b3ad136',
    raw: '0x51f88c4a88019457ba019860dd20e2e1949a107a75cff525b033a3e53cadafe3d193b570ec8a32b0541d0236ad85c5a680856b1a22f800860a9ace287800827b0c8088c48e6affd1ae82dec0b841ca5986c54398084864fe62a019f9f4594218f56f13ee9881392f714373755a123978b22ca9cc7593a22b07c67943ba73ca145f21780ef6dcf6429f76c703d4e601',
  },
  {
    chain: 'vechain',
    id: '0x5078aa3705cc4c20da1ad84a0dcaad9324619d9c1400583edc587b387c3a0b0f',
    origin: '0x3f6400f0edd707827b9220e75dc2f97d175e1ea2',
    raw: '0x51f8c54a88019457a3efd4ba3264f85ef85c940000000000000000000000000000456e6572677980b844a9059cbb0000000000000000000000009b2e496403dd86e5380ad65a6699fa55ddabfce20000000000000000000000000000000000000000000003eae3130ecc9690000085580ebc41f2860acd9c2679f282c9be80849ca5d08ec0b841f68ad4c578b2a76aa59260015f06bc3767537f2b8f0f439497d8c1c80ed7edde504840342cef4a46af3baaa22fa927353b0697b7b72c7b1c946648ecd2d9f4a000',
  },
  {
    chain: 'vechain-testnet',
    id: '0x3fa3f396564025d97155f15407120791e464909f8fce00320dedbc68d137e739',
    origin: '0x4e506ee842ba8ccce88e424522506f5b860e5c9b',
    raw: '0x51f885278801950092cc856d4220dddc9422222222222222222222222222222222222222228502540be4008085037e11d60086091bcc847600825208808654aca5ffd36fc0b8411d7df548caad1341d8976f26e66f32f99572d55b7d0f5c68dd5d17340abc43f0461cfc87d86cb406f6b329099b63327cb00640b62a064fdad2a09e08c141bc0801',
  },
  {
    chain: 'vechain-testnet',
    id: '0x1160bb8c8aa1d2391a1edd2d60662254b2e7c041ccb563fa2c6efd71e4794ae6',
    origin: '0x0d55d15c8773cc7dbac1030de141bea5bcf5616f',
    raw: '0x51f8c527880194fa50b150dd9164f85ef85c940000000000000000000000000000456e6572677980b844a9059cbb00000000000000000000000009b989e7d3e82a3f2f18779074358fba8e190b0a000000000000000000000000000000000000000000000002a03bac9b4588c00085746a528800860ae9f7bcc00082c9be8084459af841c0b8418f64b05783bbb3e529391b7eb5a7cead90f6aba931ff56944d5bc0bedc78dc7b3c465ef06214205ac9c1304e145d6852b585f79beb87b5de6255ba7081edd24c00',
  },
];

function decoded(captured) {
  const tx = Transaction.decode(Hex.of(captured.raw).bytes, true);
  if (tx.id.toString() !== captured.id) throw new Error(`${captured.id}: id`);
  if (tx.origin.toString().toLowerCase() !== captured.origin) throw new Error(`${captured.id}: origin`);
  const { body } = tx;
  const [clause] = body.clauses;
  if (body.chainTag !== CHAIN_TAGS[captured.chain]) throw new Error(`${captured.id}: chain tag`);
  return {
    chain: captured.chain,
    id: captured.id,
    origin: captured.origin,
    ...transferOf(clause),
    raw: captured.raw.slice(2),
    signing_hash: hex(tx.getTransactionHash().bytes),
    chain_tag: body.chainTag,
    block_ref: body.blockRef,
    expiration: body.expiration,
    to: clause.to,
    value: BigInt(clause.value).toString(),
    data: clause.data,
    max_priority_fee_per_gas: BigInt(body.maxPriorityFeePerGas).toString(),
    max_fee_per_gas: BigInt(body.maxFeePerGas).toString(),
    gas: Number(body.gas),
    nonce: BigInt(body.nonce).toString(),
    signature: hex(tx.signature),
  };
}

const accounts = [0, 1, 2].map(account);
const [first, second, third] = accounts;
// B3TR, VeBetter's VIP-180 token on mainnet.
const B3TR = '0x5ef79995fe8a89e0812330e4378eb2660cede699';
const transfers = [
  transfer('vet', first, Clause.transferVET(Address.of(second.address), VET.of('1234.5')), {
    block_ref: '0x019457ba019860dd', expiration: 60, max_priority_fee_per_gas: '500000000000',
    max_fee_per_gas: '20500000000000', gas: 21000, nonce: '14134328910213411550',
  }),
  transfer('vtho', first, Clause.transferVTHOToken(Address.of(second.address), VTHO.of('25.5')).clause, {
    block_ref: '0x00000a0b0c0d0e0f', expiration: 32, max_priority_fee_per_gas: '1',
    max_fee_per_gas: '10000000000001', gas: 51644, nonce: '7',
  }),
  transfer('vip180', third, Clause.callFunction(
    Address.of(B3TR), ABIContract.ofAbi(VIP180_ABI).getFunction('transfer'), [first.address, 1n],
  ), {
    block_ref: '0x0194579646030c95', expiration: 720, max_priority_fee_per_gas: '0',
    max_fee_per_gas: '340282366920938463463374607431768211455', gas: 16777216, nonce: '0',
  }),
  // The first transfer's terms under the testnet's chain tag.
  transfer('vet on the testnet', first, Clause.transferVET(Address.of(second.address), VET.of('1234.5')), {
    block_ref: '0x019457ba019860dd', expiration: 60, max_priority_fee_per_gas: '500000000000',
    max_fee_per_gas: '20500000000000', gas: 21000, nonce: '14134328910213411550',
  }, 'vechain-testnet'),
];

const fixture = {
  provenance: '@vechain/sdk-core 2.1.0; transactions from mainnet.vechain.org 2026-11-24 and testnet.vechain.org 2026-11-30',
  mnemonic: MNEMONIC,
  accounts,
  transfers,
  captured: CAPTURED.map(decoded),
};
fs.writeFileSync('core/tests/fixtures/vechain-vectors.json', JSON.stringify(fixture, null, 2) + '\n');
