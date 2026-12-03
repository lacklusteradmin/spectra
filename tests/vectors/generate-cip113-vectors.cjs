// CIP-113 smart wallet addresses and registry nodes, as
// cardano-serialization-lib reads them.
//
// A smart wallet is a base address whose payment credential is the
// deployment's programmableLogicBase script and whose stake credential is the
// owner's payment credential. The addresses are built for a phrase's base
// addresses at accounts 0 and 1 on mainnet and Preprod, and for every address
// shape that has a payment credential, under each network's deployment from
// the Cardano Foundation's bootstrap records. The CIP's own Preview example is
// rebuilt here and must match the address the CIP prints.
//
// The registry nodes are the inline datums of mainnet registry UTxOs, read
// from Koios on 2026-12-02 and pinned here by transaction output; each is
// decoded field by field as Plutus data.
// node tests/vectors/generate-cip113-vectors.cjs
const fs = require('node:fs');
const bip39 = require('bip39');
const CSL = require('@emurgo/cardano-serialization-lib-nodejs');

const PHRASE = 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about';
const DEPLOYMENTS = {
  cardano: { network: 1, logic_base: 'd91d08e381f8ef95ffbb3f8048f020d7361ded8f3abfdf66c25fa838' },
  'cardano-preprod': { network: 0, logic_base: 'be59f7750a5d947bb649e70d574d066791ec34a1dfee2a087c8511e3' },
};
const harden = (n) => 0x80000000 + n;
const root = CSL.Bip32PrivateKey.from_bip39_entropy(Buffer.from(bip39.mnemonicToEntropy(PHRASE), 'hex'), Buffer.alloc(0));
const keyCredential = (key) => CSL.Credential.from_keyhash(key.to_public().to_raw_key().hash());
const scriptCredential = (hex) => CSL.Credential.from_scripthash(CSL.ScriptHash.from_hex(hex));
const smartWallet = (network, logicBase, owner) =>
  CSL.BaseAddress.new(network, scriptCredential(logicBase), owner).to_address().to_bech32();

// The CIP's Preview example: its programmableLogicBase and a user's address.
const cipExample = {
  logic_base: 'f2182b00a37bd746e20575c9af01ab31312213514cd31e872e0a2a3e',
  address: 'addr_test1qra006fdksqadv3z09a8lqf4aw8n62nmgkra9narr683x9rn2r00tud22p3ylwhk4s85764ndh5zdpnmfmfqleagml4qkhan0d',
  printed: 'addr_test1zreps2cq5daaw3hzq46untcp4vcnzgsn29xdx8589c9z50h67l5jmdqp66ezy7t607qnt6u08548k3v86t86x850zv2q8hv2dj',
};
cipExample.smart_wallet = smartWallet(0, cipExample.logic_base,
  CSL.BaseAddress.from_address(CSL.Address.from_bech32(cipExample.address)).payment_cred());
if (cipExample.smart_wallet !== cipExample.printed) throw new Error('the CIP example does not rebuild');

const keys = root.derive(harden(1852)).derive(harden(1815));
const phrase = [];
const shapes = [];
for (const [chain, { network, logic_base: logicBase }] of Object.entries(DEPLOYMENTS)) {
  for (const account of [0, 1]) {
    const accountKeys = keys.derive(harden(account));
    const payment = keyCredential(accountKeys.derive(0).derive(0));
    phrase.push({
      chain,
      account,
      address: CSL.BaseAddress.new(network, payment, keyCredential(accountKeys.derive(2).derive(0)))
        .to_address().to_bech32(),
      smart_wallet: smartWallet(network, logicBase, payment),
    });
  }
  // Every shape with a payment credential names its owner by it, a key's as
  // type 1 and a script's as type 3.
  const accountKeys = keys.derive(harden(0));
  const paymentKey = keyCredential(accountKeys.derive(0).derive(0));
  const stakeKey = keyCredential(accountKeys.derive(2).derive(0));
  const script = scriptCredential('07'.repeat(28));
  const pointer = CSL.Pointer.new_pointer(CSL.BigNum.from_str('2498243'), CSL.BigNum.from_str('27'),
    CSL.BigNum.from_str('3'));
  for (const [address, owner] of [
    [CSL.BaseAddress.new(network, script, stakeKey).to_address(), script],
    [CSL.BaseAddress.new(network, paymentKey, scriptCredential('09'.repeat(28))).to_address(), paymentKey],
    [CSL.EnterpriseAddress.new(network, paymentKey).to_address(), paymentKey],
    [CSL.EnterpriseAddress.new(network, script).to_address(), script],
    [CSL.PointerAddress.new(network, paymentKey, pointer).to_address(), paymentKey],
  ]) {
    shapes.push({ chain, address: address.to_bech32(), smart_wallet: smartWallet(network, logicBase, owner) });
  }
  shapes.push({
    chain,
    address: CSL.RewardAddress.new(network, stakeKey).to_address().to_bech32(),
    smart_wallet: null,
  });
}

// Mainnet registry nodes (registry 484e733d…), each by the output holding it.
const NODES = [
  ['8ee8f76ee5c8c119bd1ee61344eb07f813b8318f0d62cc969ed89791f23497e4#2', 'd8799f581c01c24df7941f8b5856762fcc8aa0bb61a8c24f0911ed6aef474034d0581cb025efe5b44b43ed154419c66b0efc9cf148fd98f464e261018c89e8d87a9f581c4e9ba4785eebbeb77fe694c8451f1abec411f7774c09bbacfa3ba1acffd87a9f581cddf0363f0d73f54778e792e16bad802df5fa50061319b1f01d280a37ffd87a9f581c446fc9584df8316cfab440c60d140e2007f236cdb65180917a374fb8ffd8799f40ff581c218ba0c5b7156b13c51e41096e34f0310823adf0e0d3fc70a741f3c2ff'],
  ['642aba06dcdba9c378d7fda6897d31b5f82909d7d3a10f95a0f01dd6aa2ef70d#2', 'd8799f581ced5f6bb66712a157f0219978e8a17c5b4f9a7cb59d54714bd5984344581effffffffffffffffffffffffffffffffffffffffffffffffffffffffffffd87a9f581c708f442b9a2c48a40edcfcf84cff50eb059ec725e3a125aa1bf44718ffd87a9f581cc085c9c328a8a12ceeaf25bfd29cd1552b01a26d95682956da0cd7d0ffd87a9f581c87d71ef5f3ec494c21ec3d0f5804251be8afb2bff75a9ca02bdbe0abffd8799f40ff581c9c797108c48a6cef6354800921526526dde423ab86b735408eb160feff'],
  ['93eb6868991e06cb2c806a76762261b135535eafa468a05a3b1de0bdff5dea80#0', 'd8799f581cb6f47e52441e75240712320fd152e7bbf8b7aa11c2c3b6f761e0bbe4581ce102a5c79164c057b24b5172eb909bdbdee6023f84d339024c7c5b1fd87a9f581cc34be15de6ba21909a5a600d61b36056064fe90594bdbd511ff117ceffd87a9f581c87cb2e1bd2d85450a7574c4ab243a28f2bf4eaabe19fd58b16d855aeffd87a9f581c3c343901382560cdd602f87f90eeb62d0b6ad97d9f0ca182ae86ff53ffd8799f40ff40ff'],
];
const credential = (data) => {
  const constr = data.as_constr_plutus_data();
  const hash = Buffer.from(constr.data().get(0).as_bytes()).toString('hex');
  return { kind: constr.alternative().to_str() === '0' ? 'key' : 'script', hash };
};
const nodes = NODES.map(([output, datum]) => {
  const fields = CSL.PlutusData.from_hex(datum).as_constr_plutus_data().data();
  const globalState = Buffer.from(fields.get(6).as_bytes()).toString('hex');
  return {
    output,
    datum,
    key: Buffer.from(fields.get(0).as_bytes()).toString('hex'),
    transfer_logic: credential(fields.get(3)),
    third_party_logic: credential(fields.get(4)),
    global_state: globalState === '' ? null : globalState,
  };
});

fs.writeFileSync('core/tests/fixtures/cip113.json', JSON.stringify({
  provenance: '@emurgo/cardano-serialization-lib-nodejs 17.0.0, bip39 3.1.0',
  phrase: PHRASE,
  deployments: DEPLOYMENTS,
  cip_example: cipExample,
  phrase_vectors: phrase,
  address_vectors: shapes,
  registry_nodes: nodes,
}, null, 2) + '\n');
