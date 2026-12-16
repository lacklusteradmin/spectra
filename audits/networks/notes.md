# Network checks: notes

What each network check found and the registry encodes, newest first. The per-network table is in [README.md](README.md); the data is in the JSON files beside it.

## Base fees, tips, simulations and pool rules, 2026-12-16

Checked: 2026-12-16, read-only: each network's reference implementation or
documentation, and its built-in endpoints for today's figures. Nothing was
submitted.

| Network | Source | Finding | Core's ceiling or rule |
|---|---|---|---|
| EVM networks | Block headers sampled across the history each network's built-in endpoints serve, then ever closer around the highest seen; `eth_feeHistory` where served ([evm-base-fees.json](evm-base-fees.json)) | The highest base fee seen: Cronos EVM 118,249 gwei (2023-12-16), Flare 24,123 (2026-01-31), Ethereum Sepolia 11,645, HyperEVM 9,929 (2025-02-27), Polygon PoS 9,125 (2024-12-23), Avalanche C-Chain 5,713 (2023-12-18); Ethereum's 8,629 is a documented peak of 2022-05, before the history its endpoint serves. A sampled header can miss a spike between samples | Ten times the highest seen, or the protocol's bound where lower, rounded up to 1, 2 or 5 times a power of ten gwei and at least 500: 21 networks above 500 gwei |
| Kaia | `kaia_getParams` | `kip71.upperboundbasefee` 750 gwei, `lowerboundbasefee` 25 gwei; the bound was reached on 2023-12-16 | 1,000 gwei |
| EVM networks | MetaMask's `gas-fee-controller` fee-history estimate (removed 2024-04), ethers 6.17.0 `abstract-provider.ts`, viem 2.56.9 `estimateFeesPerGas.ts` | MetaMask took the median of five blocks' rewards at a percentile, the lower middle one; ethers and viem ask `eth_maxPriorityFeePerGas`; ethers signs twice the base fee plus the tip, viem 1.2 times | The median of the four blocks' 25th-percentile rewards |
| Chiliz Chain, Flare, XDC, Avalanche C-Chain, peaq, Kaia, Ethereum | `eth_feeHistory` as far back as each endpoint serves ([evm-tips.json](evm-tips.json)) | The highest four-block median of the 25th-percentile tip: Chiliz 2,503 gwei, Flare 1,465, XDC 618, Avalanche 100, peaq 6,400, Kaia 233, Ethereum 0.2. One Kaia block's 25th percentile reached 114,901 gwei. Avalanche and Flare serve about six hours of history and peaq 4,096 blocks | Ten times the median, rounded up: 50,000, 20,000, 10,000, 1,000, 100,000 and 5,000 gwei; Ethereum the 500 default |
| Babylon Genesis | babylon `app/ante/gas_limit.go`, `cmd/babylond/cmd/custom_babylon_config.go` | `GasLimitDecorator` refuses a transaction asking more than `DefaultMaxGasWantedPerTx`, 10,000,000, in `CheckTx` and not in a simulation; a node can set another figure | A registration's limit is at most 10,000,000 |
| TRON | java-tron GreatVoyage-v4.8.2.4 `BandwidthProcessor`, `VMActuator`, `ReceiptCapsule`, `Wallet.estimateEnergy`; `getaccountresource`, `getchainparameters`, `getcontract` on both built-in endpoints | Free bandwidth pays only while the shared pool (`publicNetLimit`, 14,400,000,000 by default) covers the transaction, and no answer carries the pool. USDT's `consume_user_resource_percent` is 30 and its `origin_energy_limit` 10,000,000; its deployer had no staked energy left. `estimateenergy` is refused by both endpoints | Free bandwidth is counted and a quote resting on it states what a spent pool burns; a TRC-20 transfer holds that bandwidth in reserve; the sender is priced as paying all of the energy |
| Solana | agave `svm/src/account_loader.rs`, `transaction_processor.rs`, `rent_calculator.rs`; the stake program's `state.rs` and `processor.rs` | The payer is checked after the fee, before the transaction runs, and again after; a stake account is 200 bytes and holds that size's rent-exempt minimum | A stake, a deactivation, a withdrawal and a token-account closure are held to the rule |
| Aptos | aptos-core `transaction_validation.move`, `authenticator.rs`, `space_pricing.rs`, the CLI's `adjust_gas_headroom`; a mainnet node's `/transactions/simulate` and gas schedule | A simulation without a signature skips only the authentication-key check, and one whose fee payer is `0x0` charges nobody. Minimum gas unit price 100 octas; a transfer to a holder used 107 gas, to a new address 5,458, an account's first to a new address 15,686 | Signed for half again the simulated gas, at most 20,000 units, at a price of at most 10,000 octas |
| Polkadot Asset Hub | pallet-nomination-pools `unbond`, `do_reward_payout`, `withdraw_unbonded`, `bond_extra`, `claim_payout`; staking-async `unbond`; pallet-delegated-staking `do_release`; `NominationPoolsApi_pool_accounts`, pool 1's ledger and reward account | A top-up, an unbond and a claim pay pending rewards first with a transfer that keeps the reward account alive; the unbond era is fixed at dispatch; a nominating pool's stake may not fall under `max(MinNominatorBond, existential deposit)` short of all of it; a matured entry worth nothing can be withdrawn. Pool 1's reward account carries a 1 DOT freeze | The same rules, read live; an entry for the current unbond era is not counted as room |

## Fee ceilings and reserves, 2026-12-15

Checked: 2026-12-15, read-only: each network's reference implementation or
governing document, and one public endpoint of each for today's figures.
Nothing was submitted.

| Network | Source | Finding | Core's ceiling or rule |
|---|---|---|---|
| Cardano | The constitution's guardrails TFPB-02, TFF-02 and UCPB-02, enforced by the guardrails script; Koios `epoch_params` | `txFeePerByte` at most 1,000, `txFeeFixed` at most 10,000,000, `utxoCostPerByte` at most 6,500. Mainnet: 44 and 155,381 in every epoch since Shelley, 4,310 now | The three ceilings |
| Algorand | go-algorand `config/consensus.go`, `data/pools/transactionPool.go` | `MinTxnFee` 1,000 microAlgos; no consensus maximum; the pool's fee per byte doubles each round two full blocks wait. A signed payment is 249 bytes | 1 ALGO a payment |
| VeChainThor | thor `thor/params.go`, `consensus/upgrade/galactica`, `api/fees`; mainnet's last 1,000 blocks | Base fee floor 10^13 wei a gas, at most a twenty-fourth more each full block; a node suggests a tip of 5% of it. Every block sampled was at the floor | Base fee 10^15; tip at most the base fee |
| Hedera | The mirror node's `/network/exchangerate` sampled from 2019-09 | Between 3.02 and 39.4 US cents an HBAR in the samples; 4.54 now | A fee bound of 1 HBAR, which $0.001 reaches at 0.1 cent |
| Babylon Genesis | 200 recent `MsgCreateBTCDelegation` transactions; consensus parameters | 1.20 to 1.46 million gas each; block `max_gas` 300,000,000 | 10,000,000 gas simulated |
| EVM networks | go-ethereum `eth/gasprice` (`DefaultMaxPrice` 500 gwei); `eth_feeHistory` in windows of 1,024 blocks back as far as each network's first working endpoint serves, up to a year ([evm-tips.json](evm-tips.json)) | The highest 25th-percentile tip, or gas price on a legacy network, per network. History could not be read for Ethereum Classic and ZKsync Era Sepolia, whose endpoints did not answer as their networks; Ethereum's reaches back a day, and nine more networks' a month or less | The larger of 500 gwei and ten times the highest suggestion seen, rounded up: 21 networks above 500 gwei, the rest at it |
| XRP Ledger | rippled `Payment.cpp`, `Fees.h`; `server_state` | A payment creates its destination only when it delivers the base reserve, else `tecNO_DST_INSUF_XRP`; `tecUNFUNDED_PAYMENT` below amount + max(reserve, fee). Reserve 1 XRP and 0.2 XRP an object; the Sponsor amendment not enabled | Both refused; the reserve kept whole, a fee stricter than the ledger |
| Stellar | stellar-core `TransactionUtils.cpp`, `PaymentOpFrame.cpp` | Available balance is the balance less (2 + subentries + sponsoring − sponsored) base reserves and selling liabilities; `PAYMENT_NO_DESTINATION` and `PAYMENT_UNDERFUNDED` charge the fee | Both refused |
| XRP Ledger | rippled `features.macro`, `AccountRootHelpers.cpp`; `feature` on two mainnet servers | The Sponsor amendment is supported and not enabled; it would count sponsoring and sponsored objects and accounts in the reserve | An account root carrying its fields is refused |
| VeChainThor, Babylon Genesis | thor `galactica.go` `CalcBaseFee`; Cosmos SDK `x/auth/ante/setup.go`, wasmd `x/wasm/keeper/ante.go` | A full block raises the base fee by a twenty-fourth, so twice the base fee covers 16 full blocks. A simulation's gas meter is the node's simulation limit or the block's 300,000,000, not the simulated transaction's limit | Unchanged |
| Polkadot Asset Hub | pallet-nomination-pools `ok_to_unbond_with`, `depositor_min_bond`; storage | A partial unbond leaves `MinJoinBond`, the depositor its minimum bond, which may unbond everything only from a destroying pool it is alone in. `MinJoinBond` 1 DOT, `MinCreateBond` 500 DOT, `MinNominatorBond` 250 DOT | The same rule, read live |
| Polkadot Asset Hub | pallet-nomination-pools `try_unbond`, staking-async `nominator_bonding_duration`; storage and constants | An unbond joins the entry for the active era plus the bonding duration, the fast-unbond duration while `AreNominatorsSlashable` is false, and needs a free entry of `MaxUnbonding` otherwise. `MaxUnbonding` 32, `BondingDuration` 28, `NominatorFastUnbondDuration` 2; nominators not slashable now | The same rule, read live |

## Substrate metadata hashes confirmed on each runtime, 2026-12-12

Checked: 2026-12-12, read-only: each network's official endpoint in
`core/data/endpoints.toml`. Nothing was submitted.

Core computed each runtime's RFC-0078 hash from its V15 metadata and
signed a transfer with it in mode 1 under a key made for the check and
discarded; `TaggedTransactionQueue_validate_transaction` then answered.
`Invalid(Payment)` means the signature verified, so the hash is the
runtime's own; the same transfer with another network's hash, or with one
bit of the hash flipped, answered `Invalid(BadProof)`.

| Network | Runtime | Hash | Core's | Another's or one bit off |
|---|---|---|---|---|
| Polkadot Asset Hub | `statemint` 2007001 | `0x647a184c…6a00a44d` | `Payment` | `BadProof` |
| Kusama Asset Hub | `statemine` 2007001 | `0x5b81b533…b69c1a76` | `Payment` | `BadProof` |
| Westend Asset Hub | `westmint` 1026003 | `0xcc9a2185…b695fc45` | `Payment` | `BadProof` |
| Astar | `astar` 2602 | `0x2e8434c7…87e32824` | `Payment` | `BadProof` |
| Bittensor | `node-subtensor` 502 | `0xd8427063…e633fce1` | `Payment` | `BadProof` |

Each hash equals the one `@polkadot-api/merkleize-metadata` gives for the
same metadata (`core/tests/fixtures/substrate-metadata-hashes.json`), which
confirms the registry's hashed symbol and decimals: DOT 10, KSM 12, WND 12,
ASTR 18, TAO 9. The metadata fixtures are these runtimes' V15 metadata.

## Substrate runtimes' metadata hash, 2026-12-12

Checked: 2026-12-12, read-only: each network's official endpoint in
`core/data/endpoints.toml`, polkadot-sdk's
`frame/metadata-hash-extension` and `substrate-wasm-builder`, RFC-0078 and
each runtime's `build.rs`. Nothing was submitted.

`TaggedTransactionQueue_validate_transaction` was called with a signed
extrinsic from a zero account with a zero signature. With
`CheckMetadataHash` in mode 1 a runtime with no hash compiled in answers
`Unknown(CannotLookup)`, and one that has a hash answers
`Invalid(BadProof)` as it does in mode 0. All five answered `BadProof`:

| Network | Runtime | Hashed symbol and decimals (`build.rs`, default branch) |
|---|---|---|
| Polkadot Asset Hub | `statemint` 2007001 | `DOT`, 10 |
| Kusama Asset Hub | `statemine` 2007001 | `KSM`, 12 |
| Westend Asset Hub | `westmint` 1026003 | `WND`, 12 |
| Astar | `astar` 2602 | `ASTR`, 18 |
| Bittensor | `node-subtensor` 502 | `TAO`, 9 |

Each serves metadata V14, V15 and V16; the hash is over V15. The symbol and
decimals were read from source and not confirmed against the deployed
hash. Core signed in mode 0 at this check; the entry above is the later
one. Bittensor's metadata (`node-subtensor` 502) also lists a signed extension
`CheckPqBinding`, empty in a transaction and in its signed payload, which
the registry did not: core refused the runtime. Read in subtensor's
`pallets/pq-keys/src/extension.rs` (main): it refuses a classical signature
from an account bound to a post-quantum key, and any call outside an
allowed list once `EcFrozen` is set; an account never bound passes. The
registry lists it, and `bittensor-finney-metadata.scale` is this runtime's
metadata.

## Tezos mainnet's protocol, 2026-12-12

Checked: 2026-12-12, read-only: `rpc.tzbeta.net`, a built-in Tezos mainnet
node, Shadownet's `rpc.shadownet.teztnets.com`, TzKT, the Octez
documentation and the protocols' source on octez master.

Mainnet and Shadownet run protocol 026, Ushuaia2
(`PtUSHuaiA2pg9vB3Lruk6qkuvu55J41qxECxUuNRXj3HDFmykQy`), which replaced 025
(`PsUshuai9…`) at mainnet level 16,046,689 through a user-activated upgrade.
The registry listed 025 alone, so every send was refused; it lists 026 now.

| Asked | Answer |
|---|---|
| `/chains/main/blocks/head/protocols`, both networks | `protocol` and `next_protocol` both `PtUSHuai…` |
| TzKT `/v1/protocols` | code 26 from level 16,046,689; code 25 from 13,857,889 to 16,046,688 |
| `/chains/main/blocks/head/context/constants` | `max_operations_time_to_live` 600, `cost_per_byte` 250, `origination_size` 257, `hard_gas_limit_per_operation` 1,040,000, `hard_storage_limit_per_operation` 60,000, `hard_gas_limit_per_block` 1,040,000: each the value the registry held for 025 |
| `simulate_operation`, 1 mutez between two funded tz1 accounts | applied; `consumed_milligas` 2,168,788, as under 025 |
| `simulate_operation`, more than the balance | `failed`, `proto.026-PtUSHuai.contract.balance_too_low` |

**Source.** Of the 518 files of `src/proto_026_PtUSHuai/lib_protocol`, 67
differ from `src/proto_025_PsUshuai`'s. Identical: `operation_repr.ml` and
its interface (the manager-operation encoding), `destination_repr.ml`,
`manager_repr.ml`, `tez_repr.ml`, and the gas tables a transfer and a
reveal are charged from (`operation_costs`, `michelson_v1_gas_costs`,
`storage_costs`, `gas_limit_repr`). `michelson_v1_gas.ml` changes the cost
of `AND` on an int and a nat and of decoding an ML-DSA-44 key, neither of
which a transfer or a reveal runs. `lib_plugin/mempool.ml` changes its
refutation and double-baking filters, not the minimal fees. The one rule
that changes for a fee payer: an operation is refused when its fees would
empty the payer, unless it delegates to itself or holds stake
(`contract_storage.ml`, `validate.ml`); a transfer's fees never empty its
account, since its amount is more than zero. The Octez changelog for 026
lists no change to the transaction or reveal operations.

**Included operations.** A tz1 reveal used 170.967 gas and the transfer
behind it 2,100.040 (`opG3GYhV…`, level 16,203,184), and a lone tz1 transfer
2,168.788 (`onr4o6tg…`, level 16,200,001): the registry's 171 and 2,101.
Taquito 25.2.0's `@taquito/local-forging` forges for `PtUSHuai…`; forging
both operations with it and appending the signature each carries
reproduces each hash, and the first's Ed25519 signature verifies. Its
forger for 026 writes the bytes its forger for 025 wrote for every
synthetic operation in `core/tests/fixtures/tezos-vectors.json`, which
holds all of them.

## Scroll and Mantle rollup fees, and BSV P2SH outputs, 2026-12-03

Checked: 2026-12-03, read-only: `eth_call`,
receipts, raw transactions and balances at a block, through the built-in
nodes `rpc.scroll.io`, `scroll-rpc.publicnode.com`, `rpc.mantle.xyz` and
`mantle-rpc.publicnode.com`.

**Scroll.** A sender's balance fell by exactly its value, `gasUsed` ×
`effectiveGasPrice` and the receipt's `l1Fee` (blocks 36,236,127 and
36,236,128). The L1 fee was about 4,500 times the execution cost: 2.24×10¹³
wei against 4.96×10⁹ for 41,292 gas at 120,107 wei. The fee comes from
Scroll's L1GasPriceOracle at `0x5300000000000000000000000000000000000002`,
whose `getL1Fee(bytes)` takes the signed RLP transaction (zstd-compressed
since the Galileo fork) and grows with its length
([scroll-contracts `L1GasPriceOracle.sol`](https://github.com/scroll-tech/scroll-contracts/blob/main/src/L2/predeploys/L1GasPriceOracle.sol));
l2geth charges it on `tx.MarshalBinary()`
([`rollup/fees/rollup_fee.go`](https://github.com/scroll-tech/go-ethereum/blob/develop/rollup/fees/rollup_fee.go)).
The oracle reverts on OP Stack's `getL1FeeUpperBound` and `getOperatorFee`.
`chains.toml` gave Scroll no rollup fee model, so a quote left the L1 fee out.

**Mantle.** A sender's balance fell by exactly `gasUsed` × `effectiveGasPrice`,
the receipt's `l1Fee` and the oracle's `getOperatorFee(gasUsed)` at the mined
block (blocks 104,084,029 and 104,084,036; operator fees 4.84×10¹⁴ and
1.16×10¹⁵ wei). The oracle at `0x42…0F` is Mantle's Arsia version
(`isArsia()` true; `isFjord()`, `isIsthmus()` and `isJovian()` revert): it
answers Fjord's `getL1FeeUpperBound` and Jovian's operator fee (`gasUsed` ×
scalar × 100 + constant), and its fee answers leave out `tokenRatio()`
(4,244), which Mantle's op-geth multiplies the Fjord cost by when it charges
([mantle-v2 `GasPriceOracle.sol`](https://github.com/mantlenetworkio/mantle-v2/blob/main/packages/contracts-bedrock/src/L2/GasPriceOracle.sol),
[op-geth `core/types/rollup_cost.go`](https://github.com/mantlenetworkio/op-geth/blob/main/core/types/rollup_cost.go)).
A receipt's `l1Fee` already includes it. `chains.toml` gave Mantle no
rollup fee model either.

**Quotes against charges.** The registry now gives Scroll `Scroll` and Mantle
`MantleArsia`. Each quote was compared with what five recent type-2
transactions were charged, at their own blocks, from their raw signed sizes:

| Network | Signed bytes | Quote ÷ charged |
|---|---|---|
| Mantle | 126, 379, 1,275, 3,707, 3,708 | 1.09, 1.72, 2.03, 2.40, 2.41 |
| Scroll | 119, 180, 236, 699, 1,304 | 1.01, 1.15, 1.57, 1.69, 2.38 |

No quote fell below its charge.

**BSV P2SH outputs.** Since Genesis, bitcoin-sv's `CheckRegularTransaction`
refuses a transaction with any P2SH output as `bad-txns-vout-p2sh`
([`src/validation.cpp`](https://github.com/bitcoin-sv/bitcoin-sv/blob/master/src/validation.cpp)),
and its `Solver` classes a P2SH script as non-standard
([`src/script/standard.cpp`](https://github.com/bitcoin-sv/bitcoin-sv/blob/master/src/script/standard.cpp)).
BSV and BSV Testnet now take P2PKH addresses alone.

## CIP-113 deployments, 2026-12-02

Checked: 2026-12-02.

The `cip113` columns of Cardano and Cardano Preprod in `core/data/chains.toml`
are the `programmableLogicBase` and registry script hashes of the Cardano
Foundation's bootstrap records, in [evidence.json](evidence.json)
(`cip113_deployments`) with their source commit. Read-only Koios reads
confirmed each: the registry's node NFTs exist under its policy and sit at its
script's enterprise address (6 nodes on mainnet, the origin among them; 132 on
Preprod), and mainnet's holders sit at `addr1z…` addresses whose payment
credential is the logic base. The CIP's Preview smart wallet example rebuilds
in cardano-serialization-lib and in core.

Mainnet's five registered policies are four test tokens and CDSA Holding AG's
registered share. Each names its own transfer-logic script, none of them one of
the platform's published modules, and each names a third-party logic script.

## Zcash NU7, 2026-11-29

Checked: 2026-11-29.

The consensus branch, endpoint answers, block spacing and the restore-height estimate behind the NU7 activation are in [evidence.json](evidence.json) (`zcash_nu7`).

## Network identities and OP Stack configurations, 2026-10-04

Checked: 2026-10-04.

[evidence.json](evidence.json) holds the identity reads behind Sui, TON, the XRP Ledger, Tron, Solana and NEAR (`network_identity_evidence`, `status_network_identities`), NEAR receipts, and Tron's TRC-10 fee and name-activation rules. The OP Stack networks' configurations are in [op-stack/](op-stack/), with their sources under `op_stack_sources`.

## Five account test networks, 2026-11-30

Checked: 2026-11-30.

Read-only checks behind Algorand TestNet, Hedera Testnet, Starknet Sepolia,
Filecoin Calibration and VeChainThor's testnet in the registry
(`core/src/registry/{algorand,hedera,starknet,networks,vechain}.rs`) and
their endpoints. Nothing was submitted to any network and no faucet was
asked for funds. Tezos Shadownet's are in
[tezos-shadownet-2026-11-30](#tezos-shadownet-2026-11-30).

Every endpoint below passed the CLI's network check (`endpoints probe`) and,
for a watched address, `balance`, `history` where it claims it, and a
`send build` that reads the account, prices the transfer and prepares it
unsigned.

### Algorand TestNet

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

### Hedera Testnet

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

### Starknet Sepolia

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

### Filecoin Calibration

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

### VeChainThor testnet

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

## Three Cosmos SDK test networks, 2026-11-30

Checked: 2026-11-30.

Read-only checks behind the Cosmos Hub, Osmosis and Injective test networks
in the registry (`core/src/registry/cosmos.rs`) and their `cosmos-rest`
endpoints. Nothing was signed or broadcast; a simulation carried no
signature. The mainnets' facts are in
[notes.md](#thirteen-cosmos-sdk-mainnets-2026-11-24).

| File | What it holds |
|---|---|
| `network-facts.json` | Per network: chain id and the source naming it live, software and SDK version from `node_info`, bech32 prefix and coin type, the public-key type a live `MsgSend` carries, fee denomination and decimals, chain-registry gas prices and the one chosen, the fee market's live answer. Per endpoint (11 checked): `node_info`, the newest block and the block 1,000 before it, the lowest block kept, `auth` and `bank` parameters, the node's `minimum_gas_price`, the fee-market route. |
| `../endpoints/services.json (cosmos_testnet_client_probes)` | Every catalogued endpoint read through the Spectra CLI built with these networks: `history --endpoint` and `send build --endpoint` (newest block's chain id, account, spendable balance, simulation, fee market, an unsigned 1-unit self-send with a memo) for a watched address, and the balance route. |

### Findings the registry encodes

- **Networks.** Cosmos Hub's live test network is `provider`, the
  Interchain Security provider chain its coordinators run as the Hub's
  analogue (`theta-testnet-001` is stopped). Osmosis's is `osmo-test-5`,
  Injective's `injective-888`. Each runs a pre-release of its mainnet's
  version or of the next: gaiad v29.1.0-rc0 on SDK 0.53.8 (mainnet v29.1.0),
  osmosisd v32.0.0-rc2 (v32.0.1), injectived v1.21.0-beta.2 (v1.20.4).
- **Keys.** Prefixes and coin types are the mainnets': `cosmos`/118,
  `osmo`/118, `inj`/60. Hub and Osmosis transfers carry
  `/cosmos.crypto.secp256k1.PubKey`. On Injective's test network 36 of the
  50 newest transfers carry `/injective.crypto.v1beta1.ethsecp256k1.PubKey`,
  the key Spectra signs with, and 14 the SDK's secp256k1, which the v1.21
  beta accepts as well.
- **Gas prices.** Each takes its mainnet's floor. The Hub's is chain-registry's
  `low` 0.01 uatom, above its Skip fee market's 0.005. Osmosis's is the
  consensus minimum of 0.03 uosmo (`ConsensusMinFee`, v32.0.0-rc2
  `x/txfees/types/constants.go:13`), which chain-registry's testnet `low` of
  0.0025 is below; the live base fee was 0.03. Injective's is `low`
  500,000,000 inj, above the 160,000,000 base fee.
- **Memos and search.** `max_memo_characters` is 512 on the Hub's test
  network and 256 on the other two, as on their mainnets. All three take
  `query=` searches.
- **Block times**, over 1,000 blocks: 6.31 s (`provider`), 0.69 s
  (`osmo-test-5`), 0.56 s (`injective-888`), recorded rounded down as 6,300,
  690 and 560 ms.
- **Endpoints.** Five Hub endpoints from four operators (two Hypha sentries,
  Polkachu, ITRocket, Cumulo), two of Osmosis's own, and four Injective
  endpoints from three operators (two of Injective Labs', PublicNode,
  Polkachu); every one passed the CLI's network check, balance and send build
  (Polkachu's Hub build failed once for the busy address below, whose
  sequence moved between the account read and the simulation).
  PublicNode's Injective gateway refuses any transaction search but one of
  `tx.height=` ("Please specify tx.height with strict equality"), so it claims
  no history; every other endpoint returned the address's history. The Hub
  test network's busiest address (about two million transfers) timed out on
  the two Hypha sentries and ITRocket, the nodes keeping the most blocks, and
  answered on Polkachu and Cumulo; a quiet address answered everywhere.
- **History reach**, from the lowest block each node keeps: on the Hub's test
  network about 15 months at ITRocket, 6 months at the sentries, 3 to 4 weeks
  elsewhere; on Osmosis's 6 weeks and 4 weeks; on Injective's 18 days at
  Polkachu and 16 hours at Injective Labs' two.
- **Explorers.** Mintscan serves each network's transactions and addresses at
  `ics-testnet-provider`, `osmosis-testnet` and `injective-testnet`, and its
  pages name the chain ids above.
- **Faucets** are in
  [../faucets/faucets.json](../faucets/faucets.json). The
  Hub's, which its testnet README names, is an HTTP endpoint rather than a
  form: `/request?address=…&chain=provider`.

## Tezos Shadownet, 2026-11-30

Checked: 2026-11-30.

Read-only checks behind `Chain::TezosShadownet` (`tezos-shadownet`) and its
`tezos-rpc` and `tzkt` endpoints. Nothing was injected; simulations and
`/helpers/forge/operations` only. Mainnet's facts are in
[tezos-2026-11-24](#tezos-support-evidence--2026-11-24).

### Which network

- Ghostnet is shut down. teztnets.com no longer lists it, its RPC, faucet
  and TzKT hostnames do not resolve, and docs.tezos.com calls it a removed
  legacy network (The Baking Sheet #269 gave it until the end of 2025; TzKT
  stopped serving it in March 2026).
- Shadownet is the long-running test network that replaced it: listed as
  long-running on teztnets.com, activated 2025-08-07, network
  `TEZOS_SHADOWNET_2025-08-07T20:00:00Z`, an Octez built-in alias since v24.
  It follows mainnet's protocol shortly after mainnet adopts one.
- Chain id `NetXsqzbfFenSTS`, the same at all three RPC nodes and in TzKT's
  `/v1/head`.

### Protocol

- It runs `PsUshuai9QapM5TGj1JpuVGkdxz5GykdnEvS6Rh8SUVrARvZLCY`, mainnet's
  Ushuaia, as both `protocol` and `next_protocol`, since level 4,003,201.
- Every constant `TezosProtocol` holds is mainnet's: `max_operations_ttl`
  600, `cost_per_byte` 250, `origination_size` 257, hard gas limits 1,040,000
  per operation and per block, hard storage limit 60,000. A reveal used 171
  gas and a transfer 2,101 in the included batch `ookfPrFr…`. Only
  `testnet_dictator`, `cycles_per_voting_period` (1) and the rollup address
  differ, none of which a transfer reads.
- `/helpers/forge/operations` of that reveal-and-transfer batch is
  byte-identical at all three Shadownet nodes and on mainnet. Taquito 25.1.1
  forges both included operations `ookfPrFr…` (reveal and transfer, level
  6,142,677) and `ooGPaVWE…` (transfer, level 6,142,653) to their own
  hashes (`tezos-vectors.json`).
- No upgrade is pending: Shadownet's voting period 312 is a proposal period
  with no proposals. Its dictator can switch protocol off mainnet's
  schedule; `send::tezos` then refuses until the new protocol is listed.
- Every node's mempool filter is mainnet's default: 100 mutez, 100 nanotez
  per gas, 1,000 nanotez per byte.

### Endpoints

| Endpoint | API | Read |
|---|---|---|
| `https://rpc.shadownet.teztnets.com` | tezos-rpc | chain id, head, balance, counter, `manager_key`, simulation |
| `https://rpc.tzkt.io/shadownet` | tezos-rpc | the same |
| `https://shadownet.smartpy.io` | tezos-rpc | the same (Cloudflare refuses a client with no user agent, as on mainnet) |
| `https://api.shadownet.tzkt.io` | tzkt | head with chain id, an account's operations paged by `lastId`, an operation by hash (`[]` when unknown) |

No ECAD or tzbeta Shadownet node exists. Simulations priced as on mainnet:
2,168,788 milligas, 64,250 mutez burned to an empty `tz1`,
`balance_too_low` over the balance.

Through the CLI built with Shadownet, for `tz1UGgv9VQV8HvZEuiuecHzmPNDfckUFr9Zj`:
every endpoint passed its network check; `balance` 6.368939 tXTZ; `history`
from TzKT, newest first (`onhsMUFe…`, `ookfPrFr…`, `ooGPaVWE…`); `send build`
of 0.000001 tXTZ at each RPC node on chain id `NetXsqzbfFenSTS` and Ushuaia,
counter 36,409,689, gas limit 2,269, fee 578 mutez.

### Faucet and explorer

- `https://faucet.shadownet.teztnets.com/`: JS-rendered; its `config.json`
  names it "Tezos Shadownet Faucet", network "Shadownet"; reCAPTCHA and
  proof-of-work, no login.
- TzKT: `https://shadownet.tzkt.io/{hash}` and `/{address}` answered 200,
  their titles naming the operation and the account.

## 0G Galileo, 2026-11-30

Checked: 2026-11-30.

Read-only checks behind `Chain::ZeroGGalileo` (`0g-galileo`), 0G's test
network, and its three `evm-json-rpc` endpoints. Nothing was signed or
broadcast.

### Identity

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

### Fees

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

### Through the CLI

The CLI built with Galileo, for the faucet's address, with each node named
by `send build --endpoint`:

- `endpoints probe`: all three reachable on chain id 16602.
- `balance`: 118.596035634600248 t0G, as the explorer shows.
- `send build` of 0.000001 t0G: at 0G's node and at dRPC, chain id 16602,
  nonce 31009, gas 21,000, tip 2,000,000,000,000 wei, max fee
  2,000,000,000,014 wei. thirdweb's alone, with no fee capability, builds
  nothing.
- `history`: no source, as on the 0G mainnet.

### Indexer and explorer

- The explorer's API at `chainscan-galileo.0g.ai/open/api` is the
  Etherscan-like variant 0G's mainnet explorer serves
  ([notes.md](#sixteen-evm-mainnets-2026-11-24)), and caps
  `offset` at 100. No keyless Blockscout serves Galileo, so its history needs
  a custom indexer, as the mainnet's does.
- `chainscan-galileo.0g.ai/tx/{hash}` and `/address/{address}` load a
  transaction (0x9af19c57…6dc6c, block 68,364,252) and an account.

## opBNB and BNB testnet tip floors — 2026-11-29

Checked: 2026-11-29.

opBNB's and BNB testnet's nodes answer `eth_feeHistory` with a zero base fee
and, for many blocks, a zero lowest tip (../endpoints/notes.md).
Core prices an EVM transfer at twice the next base fee plus the last block's
25th-percentile tip, so such a block priced the transfer at zero, which the
send path refuses. The readings below were taken on 2026-11-29 (UTC) without
API keys; every request was a read.

### The documented minimum

BNB Chain's opBNB documentation, "Gas and Fees", Current configuration
(<https://docs.bnbchain.org/bnb-opbnb/core-concepts/gas-and-fees/>, page dated
March 16, 2026):

| Network | Floor base price | Minimum priority price |
|---|---|---|
| opBNB Testnet | 8 wei (dynamic) | 1001 wei |
| opBNB Mainnet | 8 wei (dynamic) | 1001 wei |
| BSC Testnet | 0 | 0.1 Gwei (standard) |
| BSC Mainnet | 0 | 0.05 Gwei (standard) |

The page says the minimum priority price is preconfigured and that a
transaction may give any priority price above it. The older "Wallet Gas Price
Setting" page (<https://docs.bnbchain.org/bnb-opbnb/developers/set-gas-price/>,
dated July 2, 2024) says opBNB's priority fee "can also be as low as
0.000000001 gwei" (1 wei). The configuration table is the newer, per-network
statement; 1001 wei is above every tip seen included below.

### The networks' answers

| Reading | opBNB (`opbnb-mainnet-rpc.bnbchain.org`) | BNB testnet (`data-seed-prebsc-1-s1.bnbchain.org:8545`, `bsc-testnet-rpc.publicnode.com`) | BNB Chain (`bsc-dataseed.bnbchain.org`) |
|---|---|---|---|
| `baseFeePerGas`, last 30 blocks | 0 in every block | 0 in every block | 0 in every block |
| 25th-percentile reward, last 30 blocks | 0 in 18 | 0 in 20 | 0 in none; 50,000,000 to 57,000,000 wei |
| `eth_gasPrice`, `eth_maxPriorityFeePerGas` | 1,000,000 wei | 100,000,000 wei | — |

Transactions included in 40 consecutive blocks, deposit transactions
(type `0x7e`) left out, effective tip over the block's base fee:

- **opBNB** (blocks from 211,293,012): 137 transactions. Tips of 1 wei (26),
  2,000 wei (7), 5,243 wei (3), 10,000 wei (50), 100,000 wei (5) and
  1,000,000 wei (25) were included; 11 paid nothing. The 1 wei transactions
  call one contract, `0xa40e1d8ea266387088ab3904d982d146e2727f34`.
- **BNB testnet** (blocks from 145,520,780): 68 transactions. 32 tipped
  0.1 gwei, 5 tipped 0.05 gwei, the rest more; 24 paid nothing. In ten
  later blocks, the transactions paying nothing were BNB Chain's system calls
  to the validator contract `0x0000000000000000000000000000000000001000` (8)
  and two calls from one sender to
  `0xc45d8bd5829fb58efaea6005ede3b0ff43eb5d13`.

### Conclusion

The zero lowest tip is the share of each block's gas used by transactions
paying nothing, not a price either network includes a transfer at. Core
takes the documented minimum priority price as each network's tip floor:
1,001 wei on opBNB and 100,000,000 wei (0.1 gwei) on BNB testnet. BNB
Chain's own fee history gave a lowest tip at or above its documented
0.05 gwei in every block read, so it keeps none.

## Blast shutdown evidence — 2026-11-27

Checked: 2026-11-27.

Spectra catalogued Blast (`blast`, EIP-155 81457) until this record. Every
reading below was taken on 2026-11-27 from one machine; each probe was read-only
and nothing was submitted.

### Blast's own services

| Host | Result |
|---|---|
| `rpc.blast.io` | Does not resolve (NXDOMAIN) |
| `docs.blast.io` | Does not resolve (NXDOMAIN) |
| `blast.io` | "Blast Fund Recovery": ETH, WETH and USDB held on Blast, and withdrawals that never finished, are claimed on Ethereum mainnet from recovery contracts; Blast Mobile users import the mobile seed phrase into an EVM wallet to claim. The page and its script state no deadline. |
| `blastscan.io` | "Blastscan.io has been discontinued"; "Blast Mainnet API support ended October 31, 2026." |

The recovery page's script names one contract on Ethereum mainnet,
`0x9D31771458B421C7EA8A06CB8D12663E91617869`. Read through
`ethereum-rpc.publicnode.com`: 212 bytes of code (a proxy), a balance of
about 8,678.67 ETH. The script's ABI for it is `roots`, `claimed`,
`isApprovedRedeemer` and `claim` (a Merkle proof per claim). The script also
names DAI (`0x6B175474E89094C44Da98b954EedeAC495271d0F`).

### Public Blast endpoints

Each was asked `eth_chainId` and `eth_getBlockByNumber("latest")`.

| Endpoint | Result |
|---|---|
| `blast-rpc.publicnode.com` | HTTP 403, "unsupported platform" |
| `blast.drpc.org` | "chain is not available on free plan" |
| `rpc.ankr.com/blast` | HTTP 403, API key required |
| `81457.rpc.thirdweb.com` | `eth_chainId` answers `0x13e31`; every block and balance read fails with -32603 |
| `blast.blockpi.network/v1/rpc/public` | HTTP 503, "Apikey not found" |
| `blast.gateway.tenderly.co` | HTTP 404 |
| `rpc.envelop.is/blast` | HTTP 404 |
| `endpoints.omniatech.io/v1/blast/mainnet/public` | HTTP 521 |
| `blastl2-mainnet.public.blastapi.io` | "Blast API is no longer available" |
| `blast.din.dev/rpc`, `blast.gasswap.org`, `blast.rpc.subquery.network/public` | Do not resolve |
| Routescan, chain 81457 | "chain not supported" |

No endpoint returned a block.

### Announcements

Press coverage of Blast's posts on X ([The Block](https://www.theblock.co/news/business/2026-10-02-blast-ethereum-layer-2-shutting-down-417583),
[Decrypt](https://decrypt.co/379972/ethereum-layer-2-blast-shutting-down),
[Cryptopolitan](https://www.cryptopolitan.com/blast-users-year-reclaim-funds-layer-2-dark/)):
the wind-down was announced on 2026-10-02 because costs exceeded revenue;
the usual withdrawal interface ran until 2026-10-26; the network was shut
down on 2026-11-04, and the recovery site runs for 12 months, to 2027-11-04.
The deadline comes from these reports alone.

## Thirteen Cosmos SDK mainnets, 2026-11-24

Checked: 2026-11-24.

Read-only checks behind Cosmos Hub, Celestia, dYdX Chain, Terra, Kava, Injective,
Akash, Babylon Genesis, Osmosis, Dymension, Saga, Allora and BandChain in the
registry (`core/src/registry/cosmos.rs`) and their `cosmos-rest` endpoints.
Nothing was signed or broadcast; a simulation carried no signature.

| File | What it holds |
|---|---|
| `network-facts.json` | Per network: chain id, SDK version and application from `node_info`; bech32 prefix, SLIP-44 coin type and path (chain-registry `a23d0248`, Keplr registry `8cee9a15`); key type, public-key type URL and the hash a direct-mode signature is over, cited to source; fee denomination, decimals and CoinGecko id; chain-registry gas prices and each endpoint's `minimum_gas_price`; fee-market routes and a live answer; `auth` and `bank` parameters; block time from two headers ~1,000 apart; whether `timeout_height` is enforced. Per endpoint (78 checked): `node_info`, balances, accounts, the simulate route, transaction search in each form and order, received-transfer search, a transaction by hash, and how far back blocks are kept. |
| `../endpoints/services.json (cosmos_client_probes)` | Every catalogued endpoint read through Spectra's `CosmosClient`: network, latest height, account, balance and spendable balance, fee-market price, a simulated 1-unit self-send with a memo, a known and an unknown transaction's status, and the first history page. |

### Findings the registry encodes

- **Keys.** Injective and Dymension use Ethermint's `eth_secp256k1` at coin
  type 60: the address is the key's Ethereum address under the network's
  prefix, and a direct-mode signature is over Keccak-256 of the sign document,
  with the public key typed `/injective.crypto.v1beta1.ethsecp256k1.PubKey` and
  `/ethermint.crypto.v1.ethsecp256k1.PubKey`. Every other network uses the SDK's
  secp256k1 at coin type 118, except Terra (330), Kava (459) and Band (494).
  Injective's chain source is private; its signing rule is cited from
  InjectiveLabs/sdk-go.
- **Gas prices.** Each network's floor is chain-registry's `low` price.
  Cosmos Hub and Allora run Skip's `x/feemarket`
  (`/feemarket/v1/gas_price/{denom}`), Osmosis and Injective a `txfees`
  EIP-1559 base fee (`/osmosis/…/cur_eip_base_fee`,
  `/injective/…/cur_eip_base_fee`). Celestia's registry `fixed_min` (0.002)
  is below the 0.004 nodes apply by default, so its floor is `low` (0.01).
  Allora's `uallo` has 18 decimals.
- **Memos.** `max_memo_characters` is 512 on Cosmos Hub, Terra, Kava and
  BandChain and 256 elsewhere.
- **Timeouts.** Every network with public source enforces `timeout_height`;
  block times run from 0.59 s (Injective) to 9.5 s (Babylon).
- **Transaction search.** Kava (SDK 0.47.15) takes `events=` and refuses
  `query=`; the others take `query=`. A search must run newest first: nodes
  that index transactions older than the blocks they keep fail an
  oldest-first search. Injective and Osmosis answer pages shorter than asked
  and count index hits in `total`, so only an empty page ends a search.
- **Gateway errors.** The gateway answers an application error (an unknown
  account, a failed simulation, a pruned height) with HTTP 500 and the reason
  in the body.
- **Endpoints.** Two or more keyless REST endpoints from different operators
  per network. Celestia's Polkachu gateway and Saga's NodeStake gateway fail
  history searches, and Numia's Celestia gateway serves no `node_info`; the
  catalog claims only what each answered. Allora Labs' own gateway answers 401
  on the fee-market route. History reaches back days on Osmosis (6–12),
  Band (4–14) and Injective (under 16), and months to years elsewhere; Kava
  Labs and Numia keep it all.
- **Explorers.** Mintscan for eleven networks; it no longer serves Dymension
  (ezstaking.app instead) or Allora (Allora's own explorer). Allora's
  explorer links an address to `/profile/{address}`, which redirected to its
  502 error page for every address tried on 2026-11-24; it is the only address
  page the network has, and is linked.

## Sixteen EVM mainnets, 2026-11-24

Checked: 2026-11-24.

Read-only checks behind Kaia, XDC Network, Robinhood Chain, Kava EVM, Chiliz
Chain, Stable, Arc, Manta Pacific, Metis, Flare, Katana, MegaETH, Merlin Chain,
peaq, Somnia and 0G in the registry, and behind the hex block count Spectra now
sends with `eth_feeHistory`. Nothing was signed or broadcast.

| File | What it holds |
|---|---|
| `evidence.json (evm_mainnets)` | Per catalogued RPC: `eth_chainId`; `eth_feeHistory` with a hex block count, and whether the node accepts a JSON-number one; `eth_gasPrice` and `eth_maxPriorityFeePerGas`; transaction types in the last 12 blocks; a type-2 receipt's fields; a plain transfer's `eth_estimateGas`; the OP Stack gas price oracle's code and its `getL1FeeUpperBound` and `getOperatorFee` answers, and on Metis its `getL1Fee(bytes)` answer. Per catalogued indexer: keyless `txlist`, `tokentx` and `tokenlist`. Per token: code size, `decimals()` and `symbol()` at the latest block, including each coin's ERC-20 face. |
| `../endpoints/services.json (evm_fee_history_hex_count)` | Every EVM endpoint already in the catalog with the `fee` capability, asked `eth_feeHistory` with a hex block count. |
| `../tokens/sources.json` | For each new token deployment and each ERC-20 face, the issuer's or network's own page, fetched, and whether it names that exact contract. |
| `evidence.json (evm_native_faces)` | One address each on Stable, Arc and Metis: `eth_getBalance` and the ERC-20 face's `balanceOf` at the same block. |

### Findings the registry encodes

- **Hex block count.** XDC, Somnia and Metis nodes refuse a JSON-number block
  count. Every other catalogued EVM endpoint answered a hex one; the two 1rpc
  endpoints did so on a retry after rate limiting. The two Blast endpoints
  answered neither form: one returned 403 and one dropped the TLS connection.
- **Legacy-only networks.** Kava EVM's chain configuration sets no London
  block, Merlin's zkEVM decodes only legacy RLP, and Metis's l2geth has no
  typed transactions and no `eth_feeHistory`. Their recent blocks hold only
  type-0 transactions.
- **Tip floors.** Chiliz documents a 1 gwei minimum tip, and its blocks are
  mostly system transactions with a zero gas price. 0G's fee history and
  `eth_gasPrice` both put the tip at 4 gwei over a 7 wei base fee.
- **Rollup fees.** Manta Pacific, Katana and MegaETH have Fjord's
  `getL1FeeUpperBound` and an operator fee (non-zero on Katana). Metis's
  OVM-style oracle answers Bedrock's `getL1Fee(bytes)`. Robinhood Chain is an
  Arbitrum Orbit chain with no OP oracle.
- **The coin's ERC-20 face.** Stable's USDT0 at
  `0x779ded0c9e1022225f8e0630b35a9b54be713736` and Arc's USDC at
  `0x3600000000000000000000000000000000000000` are the gas coin at 6 places:
  at one block, `eth_getBalance` divided by 10^12 equals `balanceOf`. Metis's
  `0xdead…0000` returns the native balance unchanged. peaq documents its
  precompile `0x…0809` as the native balance; it has no code to read.
- **Indexers.** Keyless Blockscout indexers answer on Chiliz, Manta Pacific,
  Metis, Flare, MegaETH, Merlin and Somnia. The other nine networks have none:
  their indexers require a key or payment, refuse non-browser clients with a
  Cloudflare challenge (Robinhood Chain, Arc), or speak a variant of the
  Etherscan API (0G's `chainscan.0g.ai/open/api`).

## Kusama and Astar, 2026-11-24

Checked: 2026-11-24.

Read-only checks behind Kusama (on Kusama Asset Hub) and Astar (its Substrate
side) in the registry. Nothing was signed with a real key or broadcast; fee
quotes were asked for a transfer carrying a fixed, invalid signature.

| File | What it holds |
|---|---|
| `evidence.json (substrate_network_probes)` | Per RPC: `chain_getBlockHash(0)`, `system_chain`, `system_name`, `system_version`, `system_properties` (SS58 format, decimals, symbol), the finalized head, `state_getRuntimeVersion`, and whether `rpc_methods` lists `payment_queryInfo`, `state_call`, `author_submitExtrinsic`, `system_accountNextIndex`, `state_getMetadata` and `chain_getBlock`. |
| `evidence.json (substrate_metadata_and_accounts)` | Each network's metadata at one finalized block (spec and transaction version, size, SHA-256, and whether a second endpoint served the same bytes), and at another block every endpoint's metadata hash and its `System.Account` record for the treasury (`modlpy/trsry`). |
| `evidence.json (substrate_fee_quotes)` | `payment_queryInfo` and `TransactionPaymentApi_query_info` for a signed `transfer_keep_alive`, with best and finalized heights and a nonce. |

The runtime metadata itself is `core/tests/fixtures/asset-hub-kusama-metadata.scale`
and `astar-metadata.scale`, and the finalized blocks whose events the
dispatch-outcome test reads are `core/tests/fixtures/substrate-blocks.json`.

### Findings the registry encodes

- **Identity.** Kusama Asset Hub's genesis is
  `0x48239ef6…2eda771a` (`specName` `statemine`, chain "Kusama Asset Hub",
  SS58 format 2, KSM at 12 decimals) on the Parity, Dwellir and Stakeworld
  RPCs. Astar's is `0x9eb76c51…ec4029c6` (`specName` `astar`, SS58 format
  5, ASTR at 18 decimals) on the Astar, Dwellir, OnFinality and 1RPC RPCs.
  The SS58 registry (`@polkadot/networks`) gives the same prefixes and
  decimals, and Astar's genesis.
- **Transaction extensions.** Kusama Asset Hub (spec 2005003, transaction
  version 15) has Polkadot Asset Hub's thirteen in the same order, fees
  through `ChargeAssetTxPayment` (a tip and an optional XCM location).
  Astar (spec 2500, transaction version 3) has eight: the `frame_system`
  checks, `ChargeTransactionPayment` (a compact `u128` tip) and
  `CheckMetadataHash`. Both use `MultiAddress` and `MultiSignature`, a `u128`
  `Balance` and `AccountData` of free, reserved, frozen and flags.
- **Transfers.** `Balances.transfer_keep_alive` is pallet 10, call 3 on
  Kusama Asset Hub and pallet 31, call 3 on Astar. The existential deposit
  is 3 333 333 planck (0.000003333333 KSM) and 10^6 wei (10^-12 ASTR).
- **Fees.** Every endpoint quoted the same fee through both methods:
  59 163 625 planck (about 0.000059 KSM) and 39 656 489 331 791 367 wei
  (about 0.0397 ASTR) for the transfer.
- **Finality.** Both finalize through their relay chain; finalized heads
  trailed the best block by about 16 blocks on Kusama Asset Hub and 5 on
  Astar.
- **Astar endpoints disagree on metadata.** Dwellir's Astar node serves
  runtime 2500 metadata 24 bytes longer than the Astar and OnFinality nodes
  at the same block, though Astar's own node runs the same client as
  Dwellir's (5.51.2) and OnFinality's runs 5.50.0: Dwellir's `System.Version`
  constant lists 22 runtime APIs instead of 20. Spectra binds the metadata
  hash into a reviewed transfer, so a node that answers differently would
  refuse a transfer built on another; Dwellir is left out for Astar. The
  1RPC Astar endpoint answered intermittently with HTTP 522, Blast's Astar
  endpoint is discontinued, and OnFinality's answered intermittently with
  HTTP 504 later the same day.
- **History.** Subscan's API refuses requests without a key ("Unauthenticated
  access is disabled") on both networks. Astar's Blockscout indexes only the
  EVM side's `0x` accounts. No keyless address history was found for either.

## Starknet support evidence — 2026-11-24

Checked: 2026-11-24.

Spectra catalogs Starknet mainnet (`starknet`) with Ready (formerly Argent X)
accounts: receive, STRK and ETH balances, STRK and ETH transfers from a
deployed account and from one the send deploys first, phrase and raw-key
import, and watch-only import. Every reading below was taken on 2026-11-24.

### Accounts

| Fact | Value | Source |
|---|---|---|
| Wallet secret | The phrase's Ethereum key at `m/44'/60'/0'/0/0`, as ethers' `HDNodeWallet.fromPhrase` reads it | argent-x `WalletCryptoSharedService.restoreSeedPhrase` |
| Second seed | That key through `num.toHex` and `sanitizeBytes(…, 2)`: its leading zero bytes dropped | argent-x `ArgentSigner` constructor |
| Standard account path | `m/44'/9004'/0'/0/{index}` under the second seed's BIP-32 master | argent-x `derivationPaths.ts` (`STANDARD_ARGENT_DERIVATION_PATH`) |
| Stark key | `grindKey` of the child key (micro-starknet, now @scure/starknet) | argent-x `signer/utils.ts`; checked against argent-x `keyDerivation.test.ts` (indices 5 and 7, and its `grindKey` vector) |
| Account class | `0x036078334509b514626504edc9fb252328d1a240e4e948bef8d0c08dff45927f` (Argent account 0.4.0) | @argent/x-shared 1.79.4 (2026-08-19), `TXV3_ACCOUNT_CLASS_HASH` and the latest of `ARGENT_ACCOUNT_CONTRACT_CLASS_HASHES`; argent-contracts-starknet `deployments/account.txt` |
| Constructor | `(owner: Signer::Starknet(pubkey), guardian: Option::None)` = `[0, pubkey, 1]`; salt the public key; deployer zero | @argent/x-shared `buildConstructorCalldata`, `getAccountDeploymentPayload`; contract `constructor` at tag `update-2024Q2` |
| Signature | `[r, s]`, the concise form the 0.4.0 (and 0.5.0) account reads as its single Stark owner's | contract `parse_signature_array`; argent-x `ArgentSigner` extends starknet.js `Signer`, which returns `[r, s]` |

Account 0.5.0 (`0x073414441639dcd11d1846f287650a00c60c416b9d3ba45d31c651672125b2c2`)
was released 2025-08-14 with the note "not yet supported by Ready clients or
backend", and @argent/x-shared 1.79.4 does not list it. Of 400 consecutive
mainnet blocks read through PublicNode (to block 18,465,962), the one
`DEPLOY_ACCOUNT` deployed class
`0x4a444ef8caf8fa0db05da60bf0ad9bae264c73fa7e32c61d245406f5523174b`, not an
Argent class; among the `INVOKE` v3 senders of those blocks, the first five
Argent accounts found were all 0.4.0.

### Tokens

| Token | Contract | `symbol`, `decimals` read by `starknet_call` | Market ids |
|---|---|---|---|
| STRK, the network's own coin and fee token | `0x04718f5a0fc34cc1af16a1cdee98ffb20c31f5cd61d6ab07201858f4287c938d` | `STRK`, 18 ("Starknet Token") | CoinGecko `starknet` (its `platforms.starknet` is this contract), Coinpaprika `strk-starknet` |
| ETH (StarkGate) | `0x049d36570d4e46f48e99674bd3fcc84644ddd6b96f7c741b1562b82f9e004dc7` | `ETH`, 18 ("Ether") | the catalog's `ethereum` |

### Endpoints

Read-only JSON-RPC checks; nothing was submitted. The account read was `0x2d6cf6182259ee62a001efc67e62c1fbc0df109d2aa4163eb70d6d1074f0173`,
a funded Argent 0.4.0 account.

| Endpoint | `starknet_specVersion` | Result |
|---|---|---|
| `https://starknet-rpc.publicnode.com` (Allnodes) | 0.10.3 | `starknet_chainId` `0x534e5f4d41494e` (SN_MAIN); `getNonce` `0x2a06d`; `getClassHashAt` the 0.4.0 class, and error 20 for a counterfactual address; `call balanceOf` `["0x319a5ebe1faa6d759d","0x0"]`; `estimateFee` of a STRK transfer at the query version with a dummy signature: L2 gas `0x187540` at `0x6bc235206`, L1 data gas `0xc0`, unit FRI (`SKIP_VALIDATE`: L2 gas `0x156800`); `estimateFee` of a 0.4.0 `DEPLOY_ACCOUNT`: L2 gas `0x17fe78`, L1 data gas `0x100`; `getTransactionStatus` `ACCEPTED_ON_L2`/`SUCCEEDED`, error 29 for an unknown hash |
| `https://api.zan.top/public/starknet-mainnet` (ZAN) | 0.9.0 | The same answers; it rate-limits (HTTP 429 after eight requests in a second) |
| `https://starknet.drpc.org` (dRPC) | — | Only `starknet_chainId`; every other method "does not exist/is not available". Not listed |
| `https://free-rpc.nethermind.io/mainnet-juno` | — | TLS closed during the handshake; not verified, not listed |
| `https://rpc.starknet.lava.build` | — | HTTP 410, discontinued |
| `https://starknet-mainnet.public.blastapi.io` | — | "Blast API is no longer available" |
| `https://1rpc.io/starknet`, `https://rpc.ankr.com/starknet`, `https://starknet.blockpi.network/v1/rpc/public`, `https://api.cartridge.gg/x/starknet/mainnet` | — | Need a key |
| `https://starknet.api.onfinality.io/public` | 0.9.0 | HTTP 429 on the second request |

History: Voyager's API answers HTTP 403 without a key, and Starkscan's
`/api/v0/transactions` HTTP 404. No keyless source of an address's
transactions was found; Starknet claims no history capability.

The explorer, Voyager (`https://voyager.online/tx/{hash}`,
`/contract/{address}`), answers HTTP 403 to a non-browser client.

## Tezos support evidence — 2026-11-24

Checked: 2026-11-24.

Spectra catalogs Tezos mainnet: tz1 accounts from a BIP-39 phrase or an
Ed25519 key, XTZ balance and history, and XTZ transfers forged and signed in
core. The readings below were taken on 2026-11-24 (UTC) without API keys;
every network request was a read (GETs and `simulate_operation`).

### Network and protocol

| Fact | Value | Where read |
|---|---|---|
| Chain id | `NetXdQprcVkpaWU` | `/chains/main/chain_id` on all three nodes below; TzKT `/v1/head` `chainId` |
| Protocol | `PsUshuai9QapM5TGj1JpuVGkdxz5GykdnEvS6Rh8SUVrARvZLCY` (025, Ushuaia), `protocol` and `next_protocol` alike | `/chains/main/blocks/head/protocols`; TzKT `/v1/protocols/current` (active since level 13,857,889) |
| Pending upgrade | None: voting period 187 is a proposal period with no proposals, ending 2026-12-02 | TzKT `/v1/voting/periods/current` |
| `max_operations_ttl` | 600 blocks | `/chains/main/blocks/head/context/constants` and `/chains/main/blocks/head/metadata` |
| `cost_per_byte` | 250 mutez | constants |
| `origination_size` | 257 bytes | constants |
| `hard_gas_limit_per_operation`, `hard_gas_limit_per_block` | 1,040,000 each | constants |
| `hard_storage_limit_per_operation` | 60,000 | constants |
| `minimal_block_delay` | 6 s | constants |
| `tz5_account_enable` | false: ML-DSA-44 (`tz5`) accounts are not enabled | constants |

### Operation encoding

From the protocol's own source, `src/proto_025_PsUshuai/lib_protocol/operation_repr.ml`
(octez master, read 2026-11-24):

- A manager operation is its tag, then `source` (a public key hash: a scheme
  tag and 20 bytes), `fee`, `counter`, `gas_limit` and `storage_limit` as
  Zarith naturals. `reveal` is tag 107 (`0x6b`) and carries
  `public_key` (scheme tag and key) and an optional `proof` (one presence
  byte; only BLS keys carry one). `transaction` is tag 108 (`0x6c`) and
  carries `amount`, `destination` (22 bytes: `00` and a key hash, or `01`, a
  contract hash and a padding byte) and optional `parameters` (absent for
  `Unit` at the default entrypoint).
- An Ed25519, secp256k1 or P-256 signature is the operation's last 64 bytes,
  untagged; BLS and ML-DSA-44 signatures carry a prefix within the contents.

Taquito 25.1.1's `@taquito/local-forging` forges for `PsUshuai9…` and its
reveal schema has the `proof` field. Forging three operations included on
mainnet with it and appending the signature each carries reproduces each
operation's hash (`ootbVsgx…` at level 15,953,142, a reveal and transfer;
`ooUdbpEt…` and `oo4tJTxK…` at 15,953,458, a tz1 and a tz2 transfer), and the
Ed25519 signature of the first verifies over BLAKE2b-256 of `03` and the
forged bytes. `core/tests/fixtures/tezos-vectors.json` holds them.

### Fees, gas and storage

The default mempool filter, `src/proto_025_PsUshuai/lib_plugin/mempool.ml`:
a batch's fees must reach `minimal_fees` (100 mutez) plus
`minimal_nanotez_per_gas_unit` (100) for each unit of its gas limits plus
`minimal_nanotez_per_byte` (1,000) for each byte of the operation, shell
header (the 32-byte branch) and signature included.

`simulate_operation` on the nodes below:

| Operation | Result |
|---|---|
| 1 mutez from a revealed tz1 to an empty tz1 | applied; `consumed_milligas` 2,168,788; `allocated_destination_contract` true; 64,250 mutez burned (257 × 250) |
| 1 mutez to a funded tz1, and to itself | applied; 2,168,788 milligas, nothing burned |
| More than the balance | `failed`, `contract.balance_too_low` |
| Unit to a contract whose parameter is not `unit` | `failed`, `michelson_v1.bad_contract_parameter` |
| A transfer from an unrevealed account | HTTP 500, `contract.unrevealed_key` |
| A reveal naming another account's key | HTTP 500, `contract.manager.inconsistent_hash` |

The lone transfer's 2,168.788 gas includes the batch's signature check; the
same transfer behind a reveal used 2,101 (TzKT `gasUsed` of `ootbVsgx…`),
and a tz1 reveal 171 (TzKT's latest reveals; Taquito's `REVEAL_GAS_LIMIT.TZ1`
is also 171). `run_operation` answered HTTP 401 on rpc.tzbeta.net, so
simulations use `simulate_operation`. Taquito branches from `head~2`
(`prepare-provider.ts`), a block Tenderbake has made final.

### Accounts and keys

| Wallet | Path | Source |
|---|---|---|
| Temple | `m/44'/1729'/{index}'/0'`, SLIP-10 by `ed25519-hd-key`; exports the 54-character `edsk…` seed | `src/lib/temple/helpers.ts` `getDerivationPath`, `src/lib/temple/accounts-helpers.ts` |
| Kukai | `44h/1729h/{account}h/0h`, SLIP-10 | `src/app/libraries/hd.ts` `keyPairFromAccountIndex` |
| Umami | `44'/1729'/?'/0'` by default; Ledger Live's other templates on request | `packages/tezos/src/derivationPathUtils.ts` |
| Taquito | `44'/1729'/0'/0'` by default for `InMemorySigner.fromMnemonic` | `@taquito/signer` 25.1.1 |

Prefixes (`@taquito/utils` `prefixV2`): `tz1` 06a19f, `tz2` 06a1a1, `tz3`
06a1a4, `tz4` 06a1a6, `KT1` 025a79, `edpk` 0d0f25d9, `edsk` (seed)
0d0f3a07, `edsk` (64-byte key) 2bf64e07, `edsig` 09f5cd8612, `B` 0134,
`o` 0574.

### Endpoints

| Endpoint | API | Answered |
|---|---|---|
| `https://rpc.tzkt.io/mainnet` | tezos-rpc | chain id, protocols, `head~2` header, account summary, balance of a tz1 and a KT1, `simulate_operation` |
| `https://rpc.tzbeta.net` | tezos-rpc | the same; `run_operation` refused with 401 |
| `https://mainnet.smartpy.io` | tezos-rpc | the same with Spectra's user agent; Python's default agent is refused (Cloudflare 1010), and one earlier read answered "Upstream at capacity" |
| `https://api.tzkt.io` | tzkt | `/v1/head` chain id; `/v1/accounts/{address}/operations?type=transaction` with `lastId` paging; `/v1/operations/{hash}` (an empty list for an unknown hash) |

`https://mainnet.tezos.ecadinfra.com` and `https://mainnet.ecadinfra.com`
failed the TLS handshake from the machine the probes ran on, and are not
listed. Injection (`/injection/operation`) was not exercised: no probe
broadcasts.

### Exchanges

Native XTZ deposits need no memo: KuCoin `GET /api/v3/currencies/XTZ` chain
`xtz` `needTag: false`; Bitget `GET /api/v2/spot/public/coins?coin=XTZ`
chain `XTZ` `needTag: "false"`; HTX `GET /v2/reference/currencies?currency=xtz`
chain `xtz` `addrDepositTag: false`.

### Market identity

CoinGecko `GET /api/v3/coins/tezos`: id `tezos`, symbol `xtz`. Coinpaprika
`GET /v1/coins/xtz-tezos`: active, symbol `XTZ`.

## Peercoin support evidence — 2026-10-04

Checked: 2026-10-04.

Spectra now catalogs native Peercoin mainnet and testnet. PPC precision is six decimal places, and testnet tPPC has no market identity. Ordinary receive, balance/history, account-address discovery and native transfer flows use the same core ownership as the other UTXO networks. The existing `peercoin` source icon and generated iOS asset are reused.

### Protocol sources

The protocol values below were checked against the [Peercoin reference implementation](https://github.com/peercoin/peercoin), rather than inferred from Bitcoin defaults.

| Rule | Mainnet | Testnet | Primary source |
|---|---:|---:|---|
| P2PKH version | 55 (`P…`) | 111 (`m…` / `n…`) | [chainparams.cpp](https://github.com/peercoin/peercoin/blob/master/src/kernel/chainparams.cpp) |
| P2SH version | 117 (`p…`) | 196 (`2…`) | [chainparams.cpp](https://github.com/peercoin/peercoin/blob/master/src/kernel/chainparams.cpp) |
| Witness v0/v1 HRP | `pc` | `tpc` | [chainparams.cpp](https://github.com/peercoin/peercoin/blob/master/src/kernel/chainparams.cpp) |
| SegWit activation height | 455470 | 394215 | [chainparams.cpp](https://github.com/peercoin/peercoin/blob/master/src/kernel/chainparams.cpp) |
| Coinbase and coinstake maturity | 500 blocks | 60 blocks | [chainparams.cpp](https://github.com/peercoin/peercoin/blob/master/src/kernel/chainparams.cpp), [tx_verify.cpp](https://github.com/peercoin/peercoin/blob/master/src/consensus/tx_verify.cpp) |
| Smallest units per PPC | 1,000,000 | 1,000,000 | [amount.h](https://github.com/peercoin/peercoin/blob/master/src/consensus/amount.h) |
| Minimum fee constant | 1,000 units | 1,000 units | [amount.h](https://github.com/peercoin/peercoin/blob/master/src/consensus/amount.h) |
| Fee constant per kB | 10,000 units | 10,000 units | [amount.h](https://github.com/peercoin/peercoin/blob/master/src/consensus/amount.h) |
| Minimum ordinary output retained by Spectra | 10,000 units (0.01 PPC) | 10,000 units | [amount.h](https://github.com/peercoin/peercoin/blob/master/src/consensus/amount.h), [wallet/spend.cpp](https://github.com/peercoin/peercoin/blob/master/src/wallet/spend.cpp) |

The current [minimum-fee calculation](https://github.com/peercoin/peercoin/blob/master/src/consensus/tx_verify.cpp) is `max(1,000, 10 × complete serialized transaction bytes)`, including witness bytes. Spectra conservatively estimates final signature sizes before signing.

[Reward consensus validation](https://github.com/peercoin/peercoin/blob/master/src/consensus/tx_verify.cpp) measures maturity as the spending height minus the creating height. Spectra conservatively selects coinbase/coinstake outputs only after their verified source transaction reports at least 500 confirmations on mainnet or 60 on testnet; it does not project a future spending height from an immature output. Ordinary outputs are not subject to this reward-maturity policy.

The 0.01 PPC recipient/change floor follows [Peercoin Core's wallet policy](https://github.com/peercoin/peercoin/blob/master/src/wallet/spend.cpp). [Version 3 consensus validation](https://github.com/peercoin/peercoin/blob/master/src/consensus/tx_check.cpp) relaxes the older minimum-output rule; Spectra deliberately follows the reference wallet's ordinary-output policy rather than advertising tiny transfers.

The 21,000,000 PPC `MAX_MONEY` constant constrains individual amounts and transaction sums; the reference source explicitly distinguishes it from a lifetime supply cap. The wiki describes ongoing issuance and fee destruction, without treating that sanity bound as supply.

[SLIP-0044](https://github.com/satoshilabs/slips/blob/master/slip-0044.md) assigns coin type 6 to Peercoin. The catalog defaults to `m/44'/6'/{account}'/0/0` and additionally offers BIP49/BIP84/BIP86 paths; testnet uses coin type 1. Keys may own legacy P2PKH, nested P2SH-P2WPKH, native P2WPKH or Taproot P2TR outputs. [Deployed script validation](https://github.com/peercoin/peercoin/blob/master/src/validation.cpp) enables Taproot under the [protocol V12 fork rules](https://github.com/peercoin/peercoin/blob/master/src/kernel.cpp); the absence of Bitcoin-style BIP9 activation entries in chainparams is not evidence of non-support.

[transaction.h](https://github.com/peercoin/peercoin/blob/master/src/primitives/transaction.h) serializes a timestamp only for versions below 3. Version 3 uses Bitcoin's transaction layout. Input verification decodes old version 1/2 transaction timestamps and verifies the non-witness transaction ID; signing creates version 3 transactions. Hash-verified output scripts are retained rather than replaced with address-derived P2PKH scripts: real minting rewards commonly pay P2PK.

Private-key derivation fixtures come from the official [Cointoolkit address tests](https://github.com/peercoin/cointoolkit/blob/gh-pages/test.html). Their compressed WIF payloads are decoded to raw key hex for Spectra's existing private-key input interface. This does not add a separate WIF importer.

### Public endpoint checks

The following read-only checks ran on 2026-10-04 and 2026-10-05 (UTC). Both URLs were reached without an API key.

| Method | Mainnet | Testnet | Observed result |
|---|---|---|---|
| `GET /api/v2` | `https://blockbook.peercoin.net` | `https://tblockbook.peercoin.net` | Coin `Peercoin` / `Peercoin Testnet`, `decimals: 6`, `inSync: true`, backend Peercoin 15.0.0 |
| `GET /api/v2/address/{address}?details=txs&page=1&pageSize=1` | `PJoEeiAjRdMLJFtmHgGXKXznUCyDBreSMS` | `mpDMLa4N6hskcuJpTkcLTd4HB7Q2yF22bG` (page size 2) | Integer balances, paginated confirmed history and raw transaction hex |
| `GET /api/v2/utxo/{address}` | Same mainnet address | Same testnet address | Unspent outputs, including immature coinstake outputs |
| `GET /api/v2/estimatefee/6` | Public mainnet | Public testnet | `{"result":"0.01"}`; 10 native units per byte after six-decimal conversion |
| `POST /api/v2/sendtx/` with malformed body `00` | Public mainnet | Public testnet | Backend `-22: TX decode failed. Make sure the tx has at least one input.` |
| `GET /tx/{hash}` | Confirmed mainnet transaction below | Confirmed testnet transaction below | Explorer HTML returned successfully |

The malformed POST proves the broadcast route is connected to a backend parser. **No funded live transaction was signed or broadcast.** Signing and successful/rejected response handling are covered by local signing vectors and mocked transport tests. Live transaction acceptance remains unverified.

Mainnet block 894599 supplied transaction `6ee6e0213f4cd70e020e208d62fe9c6aeeca6db182516175bf4cef16535b8c8d`, a version 3 coinstake with an empty zero-valued first output and an 8,017.363982 PPC P2PK reward output. Its raw bytes are retained as a hash-verified API fixture. Testnet block 702804 supplied transaction `0171521554435315d7c3a3c52ce25ba6b2ef4e53c11a2f58d741d21aa79d62e2`. The UTXO list omits reward classification, so Spectra must fetch and hash-verify each source transaction before deciding whether its outputs have matured.

A second read of both reward transactions confirmed `fees: "0"` and integer `value`/`valueIn` fields. Their output-minus-input rewards are 25.237911 PPC and 25.933664 tPPC respectively, consistent with six-decimal history amounts.

The backend reports mainnet as `livenet` and testnet as `testnet`. Every Peercoin request verifies coin identity, decimal precision and that network field before reading or broadcasting. A wrong-network endpoint fails before the requested operation.

One mainnet `/block/894600` request returned HTTP 400 during the probe; `/block/894599` and all configured wallet methods succeeded. These spot checks establish present method availability, not an uptime guarantee. Each network currently has one verified public Blockbook endpoint.

The [Coinpaprika PPC record](https://api.coinpaprika.com/v1/coins/ppc-peercoin) confirms the market identifier `ppc-peercoin`; native PPC uses CoinGecko `peercoin`. No wrapped-PPC deployment is added from market-provider contract metadata.

### Deliberate limits and verification

Minting is not enabled by Spectra. It requires participating in proof-of-stake with a compatible wallet and its own lifetime/security model; adding a staking catalog row would incorrectly advertise an absent adapter. The chain and coin wiki communicate this limit. Caller-supplied network/amount assumptions are refused. Transfer fees always come from the complete prepared input/output layout, without a fixed native-fee fallback.

Input selection uses deterministic largest-first ordering. Ordinary amounts consume only the inputs they need; the MAX quote retains a subset within the transaction money bound and a conservative 100 kB serialized-size bound. Near those bounds this greedy subset can miss another valid combination, and a retained change output may make a partial send exceed the size bound. MAX therefore describes the selected subset's capacity rather than an exhaustive search across every combination. Aggregate wallet balances remain complete.

Targeted checks implemented with this addition cover both catalog identities and precision, official raw-key addresses, all four registered address formats, wrong-network/checksum rejection, Taproot account discovery, Funds Finder accounts 0–2, coinbase/coinstake maturity boundaries, ordinary unconfirmed outputs, verified zero-valued outputs, source-transaction identity/value/index checks, duplicate outpoints, old timestamps, witness transaction IDs, requested transaction-status identity and fee precision.

Independent catalog checks already passed: all TOML parses, enum and network order agree, 90 concrete networks have one presentation row each, 50 mainnet ranks are contiguous, and both Peercoin native deployments have six-decimal precision. Owned Rust files pass `rustfmt --check`.
