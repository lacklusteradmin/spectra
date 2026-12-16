# Security

Every area of core that was read for fund safety and when: what its code
was read against, what was found correct, and each finding with where it
stands. A check is read-only: nothing was signed, funded or broadcast.

| File | What it holds |
|---|---|
| [notes.md](notes.md) | Per area: the sources, the scope, what was found correct, the findings and what was not covered. |
| [findings.json](findings.json) | Every finding as data: id, area, where in the code, what is at stake, its state and the open item that covers it. |

A finding's state is one of:

- **Fixed**: the code no longer has the problem.
- **Fixed in part**: part is fixed, and the row names the
  [OPEN-ITEMS.md](../../docs/OPEN-ITEMS.md) item that covers the rest.
- **Open**: the row names the item that covers it.
- **Not a defect**: the code or
  [CHAIN-SUPPORT.md](../../docs/CHAIN-SUPPORT.md) shows the behaviour is
  right or intended, and the row says why.

When a fix lands or an item is deleted, the finding's row in `notes.md` and
in `findings.json` changes with it. An id keeps its area's stem, and a
`TD` in it marks code that is untidy rather than wrong. Two areas can hold
one defect each from its own side, so the rows count findings as each area
read them, not distinct defects.

The 290 findings stand at 74 fixed, 37 fixed in part, 173 open and 6 not a
defect. The pass that compared every finding with the code again is the
entry of 2026-12-12 in `notes.md`; the newest entry is its first.

| At stake | Fixed | Fixed in part | Open | Not a defect |
|---|---|---|---|---|
| Funds: money can be lost or misdirected | 43 | 19 | 27 | 1 |
| Information: the wallet shows something false | 10 | 7 | 35 | 2 |
| Availability: a send or a feature fails | 11 | 4 | 25 | 0 |
| Privacy | 0 | 2 | 11 | 0 |
| Debt: code that is untidy rather than wrong | 10 | 5 | 75 | 3 |

| Area | Read against | Findings | Checked |
|---|---|---|---|
| [Secrets, derivation, amounts and the send flow](notes.md#secrets-derivation-amounts-and-the-send-flow-2026-12-12) | BIP-39 and SLIP-10, ARC-26, BIP-21 and BIP-321, OWASP's password storage guidance, SQLite's pragma documentation, the SDK vectors in `tests/vectors/` | 49: 11 fixed, 6 fixed in part, 32 open | 2026-12-16 |
| [Staged send pipeline](notes.md#staged-send-pipeline-2026-12-12) | The stage invariants `docs/ARCHITECTURE.md` states, SQLite's pragma documentation, the XRP Ledger's submission and transaction cost documentation | 14: 1 fixed, 5 fixed in part, 8 open | 2026-12-12 |
| [Destination validation, payment codes and the FFI surface](notes.md#destination-validation-payment-codes-and-the-ffi-surface-2026-12-12) | BIP-21, BIP-321, EIP-681, ARC-26, SEP-7, TON's deep-link documentation, the associated token account program's interface | 21: 7 fixed, 2 fixed in part, 12 open | 2026-12-12 |
| [Network trust and dependencies](notes.md#network-trust-and-dependencies-2026-12-12) | Core's transport and endpoint code end to end, the TLS features in the manifests, rustsec.org | 19: 1 fixed, 1 fixed in part, 15 open, 2 not a defect | 2026-12-15 |
| [Bitcoin send path and Babylon staking](notes.md#bitcoin-send-path-and-babylon-staking-2026-12-12) | Babylon's Go source, UniSat's API documentation, vectors from bitcoinjs-lib, btc-staking-ts, bip322-js, runestone-lib and BIP-352 | 15: 5 fixed, 3 fixed in part, 6 open, 1 not a defect | 2026-12-16 |
| [UTXO networks other than Bitcoin](notes.md#utxo-networks-other-than-bitcoin-2026-12-12) | The networks' node sources (rusty-kaspa, dcrd, Litecoin Core's `libmw`, Peercoin, Bitcoin Gold, Dogecoin, Dash, Qtum, DigiByte, Chronik), SDK vectors | 11: 2 fixed in part, 9 open | 2026-12-12 |
| [Monero and Zcash shielded](notes.md#monero-and-zcash-shielded-2026-12-12) | wallet2's source and Monero's burning-bug post-mortem, the pinned Monero and Zcash crates' sources, vectors from monero-ts, monero-python, polyseed and zcash-test-vectors | 14: 6 fixed, 1 fixed in part, 7 open | 2026-12-12 |
| [EVM networks, Safe multisig and ENS](notes.md#evm-networks-safe-multisig-and-ens-2026-12-12) | Safe.sol 1.4.1, safe-deployments, protocol-kit, the OP Stack, Mantle and Scroll gas oracle contracts, ethereum-lists/chains, the issuers' token address lists | 17: 5 fixed, 1 fixed in part, 10 open, 1 not a defect | 2026-12-16 |
| [Solana, Sui, Aptos and NEAR](notes.md#solana-sui-aptos-and-near-2026-12-12) | The associated token account and stake programs' sources, Sui's gas documentation, aptos-core's coin and delegation modules, SDK vectors | 20: 8 fixed, 2 fixed in part, 10 open | 2026-12-16 |
| [Tron, XRP Ledger and Stellar](notes.md#tron-xrp-ledger-and-stellar-2026-12-12) | xrpl.org (transaction cost, reliable submission, reserves, `AccountDelete`), Stellar's developer documentation and SEP-53, vectors from TronWeb, the ripple libraries and the Stellar SDKs | 21: 9 fixed, 7 fixed in part, 5 open | 2026-12-16 |
| [Cardano, TON, Internet Computer and Starknet](notes.md#cardano-ton-internet-computer-and-starknet-2026-12-12) | cardano-ledger's Babbage rules, CIP-40, the Koios API specification, the ICP ledger's protobuf definitions, Argent X's signer, @ton/ton's wallet source, SDK vectors | 17: 6 fixed, 1 fixed in part, 10 open | 2026-12-12 |
| [Substrate and Cosmos SDK networks](notes.md#substrate-and-cosmos-sdk-networks-2026-12-12) | substrate-bip39, sp-core and polkadot-sdk's pallets, polkadot.js, cosmos-sdk `x/auth`, Skip's feemarket module, cosmos/chain-registry, public RPC nodes read-only | 23: 11 fixed, 3 fixed in part, 8 open, 1 not a defect | 2026-12-16 |
| [Tezos, VeChainThor and Filecoin](notes.md#tezos-vechainthor-and-filecoin-2026-12-12) | Taquito's operation schema and the Octez documentation, thor's source, lotus's `send`, the Filecoin address documentation, SDK vectors | 11: 4 fixed, 1 fixed in part, 6 open | 2026-12-15 |
| [Algorand and Hedera](notes.md#algorand-and-hedera-2026-12-12) | go-algorand's handlers, the Hiero mirror node's source, Hedera's transaction id and response code documentation, vectors from algosdk and `@hashgraph/sdk` | 12: 2 fixed in part, 9 open, 1 not a defect | 2026-12-12 |
| [Dependency advisories](notes.md#dependency-advisories-2026-12-11) | rustsec.org and the crates.io index, for every crate name in `Cargo.lock` | 26: 26 open | 2026-12-11 |
