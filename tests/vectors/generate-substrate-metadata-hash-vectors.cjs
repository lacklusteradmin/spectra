#!/usr/bin/env node
// RFC-0078 metadata hashes from @polkadot-api/merkleize-metadata, for
// core/tests/fixtures/substrate-metadata-hashes.json: the digest
// `CheckMetadataHash` binds a signature to, over each network's recorded V15
// metadata. The library reads the spec name, spec version and SS58 prefix
// from the metadata's own `System` constants and refuses ones that differ
// from those given here; the token symbol and decimals are the ones each
// runtime's build compiles into its hash.
// node tests/vectors/generate-substrate-metadata-hash-vectors.cjs
const fs = require('fs');
const crypto = require('crypto');
const { merkleizeMetadata } = require('@polkadot-api/merkleize-metadata');
const { u8aToHex } = require('@polkadot/util');

const NETWORKS = {
  polkadot: {
    file: 'asset-hub-polkadot-metadata.scale',
    specName: 'statemint', specVersion: 2007001, base58Prefix: 0, tokenSymbol: 'DOT', decimals: 10,
  },
  kusama: {
    file: 'asset-hub-kusama-metadata.scale',
    specName: 'statemine', specVersion: 2007001, base58Prefix: 2, tokenSymbol: 'KSM', decimals: 12,
  },
  'polkadot-westend': {
    file: 'asset-hub-westend-metadata.scale',
    specName: 'westmint', specVersion: 1026003, base58Prefix: 42, tokenSymbol: 'WND', decimals: 12,
  },
  astar: {
    file: 'astar-metadata.scale',
    specName: 'astar', specVersion: 2602, base58Prefix: 5, tokenSymbol: 'ASTR', decimals: 18,
  },
  bittensor: {
    file: 'bittensor-finney-metadata.scale',
    specName: 'node-subtensor', specVersion: 502, base58Prefix: 42, tokenSymbol: 'TAO', decimals: 9,
  },
};

const output = { sdk: '@polkadot-api/merkleize-metadata@1.3.3' };
for (const [network, { file, ...info }] of Object.entries(NETWORKS)) {
  const raw = fs.readFileSync(`core/tests/fixtures/${file}`);
  output[network] = {
    metadata: file,
    metadataSha256: crypto.createHash('sha256').update(raw).digest('hex'),
    ...info,
    metadataHash: u8aToHex(merkleizeMetadata(raw, info).digest()),
  };
}
fs.writeFileSync('core/tests/fixtures/substrate-metadata-hashes.json', JSON.stringify(output, null, 2) + '\n');
console.log('Generated independent Substrate metadata hashes.');
