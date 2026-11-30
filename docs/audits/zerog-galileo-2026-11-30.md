# 0G Galileo, 2026-11-30

Read-only checks behind `Chain::ZeroGGalileo` (`0g-galileo`), 0G's test
network, and its three `evm-json-rpc` endpoints. Nothing was signed or
broadcast.

## Identity

- docs.0g.ai's Galileo testnet overview names the network "0G Galileo
  Testnet", chain id 16602, token symbol 0G, RPC `https://evmrpc-testnet.0g.ai`
  ("development only, use a 3rd party RPC for production"), explorer
  `https://chainscan-galileo.0g.ai`, and two faucets: `faucet.0g.ai` and
  Google Cloud's `cloud.google.com/application/web3/faucet/0g/galileo`.
- `eth_chainId` answered `0x40da` (16602) at 0G's own node, dRPC
  (`0g-galileo-testnet.drpc.org`) and thirdweb (`16602.rpc.thirdweb.com`).
  Ankr's answered 403, Stakely's dropped the TLS connection, and PublicNode
  serves no Galileo host.
- Blocks come every 0.489 s (1,000 blocks at 0G's node, to height
  68,367,301).

## Fees

| Node | `eth_gasPrice` | `eth_maxPriorityFeePerGas` | `eth_feeHistory` rewards (1st, 50th, 99th) | base fee |
|---|---|---|---|---|
| 0G's | 2,000,000,000,007 | 2,000,000,000,000 | 2,000 gwei at each | 7 wei |
| dRPC | 4,000,000,007 | 4,000,000,000 | 4 gwei at each | 7 wei |
| thirdweb | 4,000,000,000,007 | 4,000,000,000,000 | 4,000 gwei at each | 7 wei |

The nodes disagree about the same blocks, so their rewards are each node's
configured price, not what the blocks hold. What the network includes:

- The 3,000 blocks before the head (about 25 minutes) held no transaction;
  the explorer counted 5,252,535 in all.
- The explorer's `open/api` `txlist` for the three busiest recent senders
  (`0x42645ce4…f9b2`, the faucet; `0x800d0725…8edb`; `0xb7694587…9a5a`), 50
  transactions each over 2026-11-28 to 11-30: every one paid 2,000 gwei over
  the 7-wei base fee (100) or 2,200 gwei (the faucet's 50), legacy and
  EIP-1559 alike. None paid less.

So Galileo's floor is 2,000 gwei (`Chain::evm_min_priority_fee_wei`): a
quote of dRPC's 4 gwei is raised to it. thirdweb's node is not asked for fees,
as its 4,000 gwei is twice what the network includes at.

A plain transfer between accounts estimates 21,000 gas at all three nodes.

## Through the CLI

The CLI built with Galileo, for the faucet's address, with each node named
by `send build --endpoint`:

- `endpoints probe`: all three reachable on chain id 16602.
- `balance`: 118.596035634600248 t0G, as the explorer shows.
- `send build` of 0.000001 t0G: at 0G's node and at dRPC, chain id 16602,
  nonce 31009, gas 21,000, tip 2,000,000,000,000 wei, max fee
  2,000,000,000,014 wei. thirdweb's alone, with no fee capability, builds
  nothing.
- `history`: no source, as on the 0G mainnet.

## Indexer and explorer

- The explorer's API at `chainscan-galileo.0g.ai/open/api` is the
  Etherscan-like variant 0G's mainnet explorer serves
  ([evm-mainnets-2026-11-24](evm-mainnets-2026-11-24/README.md)), and caps
  `offset` at 100. No keyless Blockscout serves Galileo, so its history needs
  a custom indexer, as the mainnet's does.
- `chainscan-galileo.0g.ai/tx/{hash}` and `/address/{address}` load a
  transaction (0x9af19c57…6dc6c, block 68,364,252) and an account.
