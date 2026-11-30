# Five account test networks, 2026-11-30

Read-only checks behind Algorand TestNet, Hedera Testnet, Starknet Sepolia,
Filecoin Calibration and VeChainThor's testnet in the registry
(`core/src/registry/{algorand,hedera,starknet,networks,vechain}.rs`) and
their endpoints. Nothing was submitted to any network and no faucet was
asked for funds. Tezos Shadownet's are in
[tezos-shadownet-2026-11-30](tezos-shadownet-2026-11-30.md).

Every endpoint below passed the CLI's network check (`endpoints probe`) and,
for a watched address, `balance`, `history` where it claims it, and a
`send build` that reads the account, prices the transfer and prepares it
unsigned.

## Algorand TestNet

- **Identity.** Genesis id `testnet-v1.0`, hash
  `SGO1GKSzyE7IEPItTxCByw9x8FmnrCDexi9/cOUJOiI=`
  (`4863b518…5093a22`): Algorand's network docs, go-algorand's
  `ledger/eval/eval.go` constant, the SHA-512/256 of
  `installer/genesis/testnet/genesis.json`, and every node's
  `/v2/transactions/params`. It runs mainnet's consensus version, so
  `MinBalance` 100,000 and `MaxTxnLife` 1,000 hold (an unused account reads
  `min-balance` 100,000).
- **Endpoints.** algod at Nodely (`testnet-api.4160.nodely.dev`,
  `testnet-api.algonode.cloud`, one operator under two names, as on
  mainnet); indexers at `testnet-idx.4160.nodely.dev` and
  `testnet-idx.algonode.cloud`. dRPC's algod is Nodely's behind another
  name and serves no indexer; PublicNode, PureStake and GetBlock serve none.
- **A transaction's genesis id is optional.** go-algorand checks `gen` only
  where a transaction carries it, and the indexer then writes no
  `genesis-id`: 10 of 322 recent TestNet payments lack it, and every
  transaction on `CCKO2ZHB…`'s first page. Core required both, so that page
  was refused; it now requires the hash and checks the id where present
  (mainnet showed none in 353 recent payments, but allows the same).
- **CLI.** For `FQ6DQXBI…RUZA`: 371.490193 tALGO; 50 history entries at each
  indexer; `CCKO2ZHB…`'s history, 2 entries; `send build` at each algod
  binding `testnet-v1.0` and its hash, fee 1,000, valid 1,000 rounds.
- **Faucet** `https://lora.algokit.io/testnet/fund`, where the docs'
  dispenser redirects: "Lora Fund testnet", "Active network TestNet"; funding
  needs a login. **Explorer** Lora (`/testnet/transaction/{hash}`,
  `/testnet/account/{address}`); Allo serves no TestNet.

## Hedera Testnet

- **Identity.** Ledger id `0x01` (HIP-198; the SDK's `LedgerId.TESTNET`).
  `@hashgraph/sdk` writes `0.0.98-xyuwa` on it, `0.0.98-oljor` on mainnet
  (`hedera-vectors.json`). The mirror's block 0 hash is
  `0x5699954170cc…e8883`, record file
  `2024-02-01T18_35_20.644859297Z.rcd.gz`.
- **Resets.** The last reset was 2024-02-01; none is scheduled (a v0.79
  upgrade is on 2026-12-01). A reset, announced weeks ahead, gives a new
  block 0 and new account ids: the pinned hash then refuses the mirror until
  it is updated, and stored accounts no longer exist.
- **Endpoints.** The public mirror `testnet.mirrornode.hedera.com`, the only
  keyless one (hgraph and Arkhia need keys), answers every route mainnet's
  does in the same shapes. Its address book lists 7 nodes (0.0.3–0.0.9), each
  with port 50212 and a `node_cert_hash` that matched a live TLS handshake to
  0.0.3 and 0.0.4. The exchange rate (154,994 cents per 30,000 HBAR) and a
  transfer's fee (193,555 tinybars) match mainnet's; accounts above 1,000
  are users'.
- **CLI.** For `0.0.7399329` (ECDSA): 453,798.47442422 tHBAR; 25 history
  entries; `send build` to `0.0.10363022` for nodes 0.0.9, 0.0.3 and 0.0.4,
  fee bound 1,937,347 tinybars.
- **Faucet** `https://portal.hedera.com/faucet`: "Testnet", "Receive 10
  testnet HBAR per day" for a pasted address, no login. An EVM address it
  funds becomes a hollow account with no key, which a key cannot find; a
  Portal account comes with its own. **Explorer** HashScan
  (`/testnet/transaction/{hash}`, `/testnet/account/{address}`).

## Starknet Sepolia

- **Identity.** `starknet_chainId` `0x534e5f5345504f4c4941`
  (`SN_SEPOLIA`) at every node. STRK's contract is mainnet's address with
  mainnet's class (symbol STRK, 18 decimals), and the Argent 0.4.0 account
  class is declared with a byte-identical program; 31 accounts deployed
  themselves with it since block 18,800,000. Starknet 0.14.4, as mainnet.
- **Endpoints.** PublicNode (spec 0.10.3), ZAN (0.9.0) and dRPC (0.10.3)
  answer nonces, class hashes, calls, `estimateFee` of a transfer and of a
  deployment, and transaction status. Nethermind's, Blast, Lava and
  Cartridge are gone; Ankr and Alchemy need keys. No keyless history.
- **Fees.** L1 data gas costs about 620 times mainnet's in FRI and moved 5%
  in minutes; a transfer still estimates about 0.069 STRK, inside half again.
- **CLI.** For Ready account `0x042b6448…e02f`: 0.38615188874533536 tSTRK;
  `send build` at each node on `SN_SEPOLIA`, nonce 3, l2 gas 3,007,320.
- **Faucet** `https://faucet.starknet.io/` (docs link
  `starknet-faucet.vercel.app`, the same page): "Sepolia Faucet by the
  Starknet Foundation", 100 STRK a day, no login. **Explorer** Voyager
  (`sepolia.voyager.online/tx/{hash}`, `/contract/{address}`), read in a
  browser.

## Filecoin Calibration

- **Identity.** `StateNetworkName` `calibrationnet`; genesis CID
  `bafy2bzacecyaggy24wol5ruvs6qm73gjibs2l2iyhcqmvi7r7a4ph7zx3yqd4` at four
  nodes and in the docs; addresses under `t`. Network version 29, as
  mainnet; base fee 128 attoFIL.
- **Derivation.** Glif's wallet derives Calibration accounts at
  `m/44'/1'/…`, and Zondax's `keyDerive` writes a `t` address there:
  `t1nplex3wgsdyunrpcrsbt5kgavusj6iwf5l2fh2a` at account 0 of the test
  phrase, as `@glif/filecoin-address` encodes the same key.
- **Endpoints.** Lotus at Glif, Filfox and dRPC (Ankr is left out, as on
  mainnet: its `StateSearchMsg` answers null for a mined message); history at
  `calibration.filfox.info/api/v1`, mainnet's shape. Glif keeps about 2,000
  epochs of messages.
- **CLI.** For `t1yfwnewulnhz3qgv6uifqq33lvixv67b2chtv5ca`:
  99.998999277424680312 tFIL; 2 history entries, and 100 for the busy
  `t15ydyu3d…`; `send build` at each node, gas limit 1,523,078. Calibration's
  message `bafy2bzacedpqgo6…` (block 4,289,656) rebuilds to its CIDs, and its
  signature recovers its `t1` sender (`filecoin-vectors.json`).
- **Faucet** `https://beryx.io/faucet`, docs-linked, server-rendered:
  "receive calibration test FIL", 5 every 12 hours, no login (the docs'
  ChainSafe/Forest faucet refused the read with a Cloudflare challenge).
  **Explorer** Filfox (`calibration.filfox.info/en/message/{hash}`,
  `/en/address/{address}`).

## VeChainThor testnet

- **Identity.** Genesis id
  `0x000000000b2bce3c70bc649a02749e8687721b09ed2e15997f466536b20bb127`,
  chain tag `0x27`, at five hostnames and in `@vechain/sdk-core`'s
  `networkInfo.testnet`. VTHO is the same built-in Energy contract. Thor
  2.5.1; base fee 10^13, suggested tip 5×10^11, 10-second blocks, as on
  mainnet; Galactica and later forks are active.
- **Endpoints.** Two operators: VeChain's `testnet.vechain.org` (for which
  `testnet.vecha.in`, `sync-testnet.vechain.org` and
  `vethor-node-test.vechaindev.com` are aliases) and SafeTech's
  `testnetc1.vechain.network`. Every route core reads answered at both:
  accounts, calls and simulations, `/fees/priority`, transfer and event logs
  with pagination, receipts. The submission route was not exercised.
  Veblocks', VeChain Energy's and `testnetc2` hosts do not exist.
- **CLI.** For `0x4f6fc409…277e`: 7,842,248,482.05 tVET; 100 history entries
  at each node; `send build` at each, chain tag 39, gas 21,000, max fee
  2.05×10^13. Two transactions the testnet node served rebuild byte for byte
  (`vechain-vectors.json`).
- **Faucet** `https://faucet.vecha.in/`, docs-linked: "VeChain TestNet
  Faucet"; a claim needs a wallet-signed certificate and reCAPTCHA.
  **Explorer** `explore.vechain.org/transactions/{hash}?network=testnet`
  and `/address/{address}?network=testnet` (`explore-testnet.vechain.org`
  no longer resolves).
- **Mainnet aside.** `mainnet.vecha.in`, one of mainnet's five catalogued
  nodes, is an alias of `mainnet.vechain.org`, not a second operator.
