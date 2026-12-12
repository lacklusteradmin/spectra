# Endpoint checks: notes

What each endpoint check found, newest first. The per-endpoint table is in [README.md](README.md).

## Monero Stagenet's daemons over HTTPS, 2026-12-12

Checked: 2026-12-12, read-only and without credentials: the four built-in
Monero Stagenet daemons, each asked `GET /get_info` over HTTPS and over
plain HTTP on the port the catalog names.

| Daemon | Over HTTPS | Over HTTP |
|---|---|---|
| `stagenet.xmr-tw.org:38081` | no TLS on the port | HTTP 200; `nettype` stagenet, `synchronized` true |
| `node.monerodevs.org:38089` | a self-signed certificate with no issuer, as monerod generates one | HTTP 200; `nettype` stagenet, `synchronized` true |
| `node2.monerodevs.org:38089` | the same | HTTP 200; `nettype` stagenet, `synchronized` true |
| `xmr-lux.boldsuck.org:38081` | a certificate issued by CAcert, which core's webpki roots do not hold; with verification off it answers as a synchronized Stagenet daemon | an empty reply, on each of three tries |

No Stagenet daemon offers a certificate core can verify, so the first three
rows stay `http://`. `xmr-lux.boldsuck.org` answers core over neither, and
its row is removed. Nine other public Stagenet hosts asked over HTTPS did
not answer.

## Monero's mainnet daemon over HTTPS, 2026-12-12

Checked: 2026-12-12, read-only and without credentials:
`xmr-node.cakewallet.com:18081`, the built-in Monero mainnet daemon, which
the catalog reached over plain HTTP. A daemon's answers set a send's fee
rate and decoys and carry its broadcast, and plain HTTP lets anyone on the
path change them or see which transaction a wallet submits.

| Asked | Answer |
|---|---|
| `GET /get_height` over HTTPS | HTTP 200; the certificate chains through Let's Encrypt to ISRG Root X1 |
| `get_info` over HTTPS | `nettype` mainnet, `synchronized` true, `status` OK |
| Core's own probe (`spectra endpoints probe --chain monero`), with the catalog row changed to `https://` | reachable |

The catalog row is `https://` now. The Stagenet daemons are in
[their own check](#monero-stagenets-daemons-over-https-2026-12-12).

## lightwalletd transaction lookups, 2026-12-12

Checked: 2026-12-12, read-only and without credentials: the
four built-in lightwalletd servers (`zec.rocks`, `na.zec.rocks`,
`eu.zec.rocks` and `testnet.zec.rocks`), asked `GetTransaction` through
core's gRPC channel. Core reads the answer in two places: a wallet
transaction's status during a sync, and whether a server already holds the
first of a TEX payment's two transactions before that payment is sent again.
It takes `NotFound` alone for a transaction the server does not know, and
any other error as a failure. The answers are in
[services.json](services.json) (`zcash_transaction_lookups`).

| Asked | Answer, on all four |
|---|---|
| An id no chain holds (two of them) | gRPC `NotFound`, "getrawtransaction … failed: -5: Transaction not found in mempool or best chain" |
| The last transaction of the block three below the tip | The transaction, with that block's height |
| A transaction in the mempool | Not seen: `GetMempoolTx` returned none at the time |

All four run lightwalletd v0.6.3: over Zakura 1.9.3 at `zec.rocks`, Zebra
7.2.0 at `na` and `eu`, and Zebra 8.0.0-rc.1 on testnet. A server a user
adds that answers an unknown id with another code fails a TEX payment before
anything is sent, and a sync while a transaction of the wallet's is pending.

## Six UTXO test networks without an indexer, 2026-12-11

Checked: 2026-12-11, read-only and without credentials:
candidate providers for the six UTXO test networks with no built-in indexer
(Bitcoin Cash Testnet 3, Dogecoin, Zcash, Decred Testnet 3, Dash and Litecoin
testnets), found by web search, the networks' own documentation and the Zcash
community's explorer directory. Each was asked its tip and its genesis block
through the routes of the API it speaks; TestnetScan's Litecoin testnet
Esplora, the one candidate in an API core reads for its network that
answered at all, was also put through the capability probe and core's
network check as a catalog row. The answers are in
[candidates.json](candidates.json). None passed, and the catalog is
unchanged: each network still needs a configured endpoint before a read.

| Network | Core reads | Candidate | Found |
|---|---|---|---|
| Litecoin testnet | Blockbook, Esplora, BlockCypher | TestnetScan's Esplora (`testnetscan.com/ltc-testnet/api`) | Its health route reported its Litecoin node down (`"rpc": {"ok": false}`), and answered nothing in 25 s. Every other route answered HTTP 503 "Backend temporarily unavailable", or nothing; the tip it gave once, 5,066,231, was 74,504 blocks below Bitcore's that minute (5,140,735). The probe found no sample, its fee routes answered 503, and its broadcast route refused the undecodable payload with HTTP 400 "broadcast failed: node unavailable"; core's check timed out on `block-height/0`. |
| | | litecoinspace's testnet (`litecoinspace.org/testnet/api`) | HTTP 502 from Cloudflare; removed on 2026-12-10, when it timed out. |
| | | BlockCypher (`api.blockcypher.com/v1/ltc/test`, `test3`) | HTTP 404: no Litecoin test network. |
| | | BitPay's Bitcore (`api.bitcore.io/api/LTC/testnet`) | Answers keyless as Litecoin testnet: genesis `4966625a…3e29a0`, core's, and tip 5,140,759. Bitcore's API is not one core reads. |
| Bitcoin Cash Testnet 3 | Blockbook, BCH REST v2 | BitPay's Bitcore (`api.bitcore.io/api/BCH/testnet`) | Its BCH testnet is testnet4: genesis `000000001dd410c4…44fd9f7b`, Bitcoin Cash Node's `CTestNet4Params`, not testnet3's `000000000933ea01…d77f4943`. |
| | | FullStack.cash's testnet3 REST (`testnet3.fullstack.cash/v4`) | Every route answers its website's HTML page. |
| | | Bitcoin.com's testnet REST (`trest.bitcoin.com/v2`) | Redirects to bitcoin.com's website. ActorForth's REST has no testnet host. |
| | | BlockExplorer.cash | Shows testnet3 pages but serves no Blockbook route (`/api/v2`, `/testnet3/api/v2`: HTTP 404). |
| | | loping.net (`tbch.loping.net`) | A btc-rpc-explorer; `/api/v2` is HTTP 404. |
| Dogecoin testnet | BlockCypher, Blockbook | BlockCypher (`api.blockcypher.com/v1/doge/test`, `test3`) | HTTP 404: no Dogecoin test network. |
| | | QED's Esplora (`doge-electrs-testnet-demo.qed.me`) | HTTP 522 from Cloudflare (its origin unreachable). Esplora is not an API core reads for Dogecoin. |
| | | BitPay's Bitcore (`api.bitcore.io/api/DOGE/testnet`) | Answers keyless; the block it calls 0 is block 1, whose parent is Dogecoin Core's testnet genesis `bb0a7826…7350559e`. Not an API core reads. |
| Zcash testnet | Blockbook | none | The Zcash community's explorer directory lists Blockbooks for mainnet alone (`blockbook.zec.rocks`, `blockbook.zec.zelcore.io`, `zecblockexplorer.com`); zec.rocks' testnet Blockbook was planned in September 2025 and no host for it resolves. The testnet explorers there (zcashexplorer.app, zexplorer.app, CipherScan) speak their own APIs. Core's transparent Zcash builder reads the consensus branch from Blockbook alone. |
| Decred Testnet 3 | Insight | dcrdata's testnet (`testnet.dcrdata.org`, `testnet.decred.org`) | HTTP 503 from nginx, and TLS decode errors and timeouts between; it answered 503 on 2026-09-30 too. No other testnet dcrdata was found. |
| Dash testnet | Blockbook, BlockCypher | Dash Core Group's Insight (`insight.testnet.networks.dash.org/insight-api`) | Answers keyless as Dash testnet: genesis `00000bafbc94…3bf8bc2c`, Dash Core's, 1,608,418 blocks, Insight 4.0.8. Core's Insight adapter reads Decred's dcrdata alone. |
| | | BlockCypher (`api.blockcypher.com/v1/dash/test`, `test3`) | HTTP 404: no Dash test network. |
| | | chain49 (`api.chain49.com/dash-testnet`) | HTTP 404 asked without a key. |

What would give each a provider: an adapter for BitPay's Bitcore API
(Litecoin and Dogecoin testnets, with Dogecoin's heights off by one); Dash's
Bitcore Insight read by an Insight adapter that is not Decred's (Dash
testnet); a testnet3 indexer for Bitcoin Cash, a Blockbook for Zcash testnet
and a running testnet dcrdata, none of which was found.

## The failures checked again, 2026-12-10

Checked: 2026-12-10, read-only and without credentials.
Each endpoint that failed the run below on the service was probed again
alone (`python3 -B audits/endpoints/probe --id … --workers 1`), and those
still failing were asked by core (`spectra endpoints probe --chain …`) and by
curl. `capabilities.json` keeps the run's records, the six endpoints since
removed among them; the README gives each row's later result.

### Removed from the catalog

| Endpoint | Found |
|---|---|
| 1rpc's Ethereum (`1rpc.io/eth`) | HTTP 410 "This endpoint has been discontinued", and the usage limit again. |
| 1rpc's Sepolia (`1rpc.io/sepolia`) | "chain is not available on free plan, please upgrade to paid plan", then the usage limit. |
| 0xrpc's Mordor (`0xrpc.io/mordor`) | The host no longer resolves, to core as to the probe. Mordor keeps ETC Cooperative's and etc-network's nodes. |
| Kava's own REST (`api.data.kava.io`) | HTTP 503 to every request, and to core. Kava keeps PublicNode's and Polkachu's. |
| zelcore's Dash Blockbook (`blockbook.dash.zelcore.io`) | HTTP 500 "Service unavailable" to every request, and to core. Dash keeps BlockCypher's and Atomic Wallet's. |
| litecoinspace's testnet (`litecoinspace.org/testnet/api`) | Every request timed out, core's too; its mainnet answers. Litecoin testnet keeps only its peer-to-peer history. |

### Claims narrowed

- **SmartPy's Tezos node loses `broadcast`.** Its injection route timed out and answered nothing in 60 seconds to curl; its
  reads pass. Tezos keeps TzKT's and tzBeta's broadcast.
- **LOBSTR's Horizon loses `history` and `token-history`.** It keeps 553,661
  ledgers (about a month; Stellar's own Horizon keeps 6.3 million) and
  answers HTTP 404 for the payments of an account with none in them.
  `verification` stays: a transaction older than those ledgers is 404 too,
  but one being confirmed is new.
- **PublicNode's Arbitrum and OP nodes lose `verification`.** Each refuses
  `eth_getTransactionReceipt` as an archive request needing a personal
  token (HTTP 403), for a transaction in the latest block too,
  so it confirms no send. Arbitrum keeps Arbitrum's own node and 1rpc's, OP
  Optimism's own and 1rpc's.

### Core and the probe corrected

- **A NearBlocks page without `meta` ends the list when it holds fewer rows
  than were asked for.** `assets/fts?limit=250` for an account holding four
  tokens answers `{"data": [...]}` alone; asked for two at a time, it gives
  `meta.next_page`, and the last page behind a cursor gives `meta.prev_page`.
  Core refused the short page, so a NEAR account's token discovery failed;
  a full page without `meta` is still refused.
- **The probe takes a tip floor from the concrete network**, as
  `evm_min_priority_fee_wei` is: BNB testnet's own 0.1 gwei (before: BNB
  Chain's, none), with which its fee passes.

### Kept

- **Passed when asked alone:** TronGrid's two, TON Center's testnet v2 and
  UniSat's Fractal, dYdX's kingnodes and Cosmos
  Hub testnet's Polkachu. The 429s were the run's own volume; the
  two simulations were a block or a sequence behind a busy sample account.
- **1rpc's other 11 failing endpoints** still answer "usage limit for your current
  plan" to the development machine, as after the 2026-11-26 run's first hour.
- **dcrdata** answers core and curl; the probe's TLS handshakes are refused
  with a decode error.
- **PublicNode's BNB, Base and Polygon nodes**, which refuse an unknown
  hash's receipt as an archive request, as on 2026-11-26, and read a mined
  transaction's.
- **The pruned Cosmos nodes** (Injective's own and testnet's two, Dymension's
  crouton, Allora's own) name their lowest kept block, from which core reads
  a history.
- **Cosmos Hub testnet's polypore sentries and ITRocket** timed out again on
  a busy sample's sent search; Cumulo and Polkachu answer it.
- **Monad's "screening unavailable"** to the undecodable broadcast, as on
  2026-11-26.
- **XRPL altnet** lists no transactions for the token sample's account,
  which holds a trust line; its `history` passes.
- **NearBlocks** answered HTTP 429 to later requests from the development machine.

## Every built-in endpoint's claims, 2026-12-10

Checked: 2026-12-10, read-only and without credentials:
the capability probe (`python3 -B audits/endpoints/probe`) over every
endpoint in `core/data/endpoints.toml`, each claimed capability exercised
with the requests Spectra's adapter makes, against a sample address, token
and transaction derived from the network itself. A broadcast route was sent
a payload that decodes to no transaction. The probe now reads each network's
facts from `core/src/registry/`, a test network's struct update included;
before, it stopped at loading. 0G Galileo's three endpoints were probed again
alone, once the probe read that network's chain id. Core's own
network check (`identity.json`) was not run again: each README row gives its
network result with the date it was checked.

### Results

`capabilities.json`: 332 endpoints on 136 networks. 254 passed every claim
the probe checks; the two Babylon Genesis gateways also pass `staking`, which
the probe cannot check, from the 2026-12-09 check below, so the file counts
256. Of 1,546 claimed capabilities, 1,338 passed, 164 failed, 40 were
unchecked and 4 had no check in the probe. The 78 endpoints with a failure:

| Cause | Endpoints |
|---|---|
| No sample on the network: no recent funded sender, payment or transfer the probe could use (Algorand testnet 4, Filecoin Calibration 4, 0G Galileo 3, Merlin 2, VeChain testnet 2, BSV testnet, Kaspa, Peercoin testnet) | 18 |
| 1rpc: its usage limit on 11 networks (5 others passed); Ethereum's route discontinued; Sepolia's "not available on free plan" | 13 |
| gRPC (lightwalletd), Litecoin's peer-to-peer protocol and Hedera's consensus nodes: core's probe only | 10 |
| PublicNode: a receipt refused as an archive request that needs a personal token (Arbitrum, OP, BNB, Base, Polygon) | 5 |
| A Cosmos history search below the node's lowest kept block, HTTP 500 code 13 (Injective's own, Dymension's crouton, Allora's own, Injective testnet's sentry and k8s) | 5 |
| Timeouts: Cosmos Hub testnet's sent search on both polypore sentries and ITRocket, Litecoin testnet's litecoinspace, SmartPy's Tezos broadcast | 5 |
| `staking` claimed with no check in the probe (Koios' two, Babylon's two) | 4 |
| Down: Kava's own REST (HTTP 503), zelcore's Dash Blockbook (HTTP 500), 0xrpc's Mordor (the host no longer resolves), dcrdata (TLS handshakes refused) | 4 |
| Keyless rate limits: TronGrid's two (HTTP 429), TON Center's testnet broadcast (HTTP 429) | 3 |
| Monad: "screening unavailable" (HTTP 503) to the undecodable broadcast | 2 |
| NearBlocks: a page without `meta`, which core refuses (mainnet `assets/fts`, testnet `ft-txns`) | 2 |
| A Cosmos simulation a block or a sequence behind the chain: dYdX's kingnodes, Cosmos Hub testnet's Polkachu | 2 |
| PublicNode's BNB testnet: fee history prices a transfer at zero, which core refuses; it and OP Sepolia have no ERC-20 to read | 2 |
| LOBSTR's Horizon: HTTP 404 for an account's payments and a transaction | 1 |
| UniSat's Fractal: "get tx failed" for the sample transaction | 1 |
| XRPL altnet: `account_tx` lists no transactions for an active account | 1 |

### Since 2026-11-26

- **First checked by the probe.** Of the 33 test-network endpoints added
  since, 13 pass every claim: Tezos Shadownet's four, Starknet Sepolia's
  three, Osmosis testnet's two, Injective testnet's PublicNode and Polkachu,
  Cosmos Hub testnet's Cumulo and Hedera testnet's mirror.
- **Now passing.** Both Starknet nodes (no sample on 2026-11-26),
  BlockCypher's four, UniSat's Signet (HTTP 403 on 2026-12-09), mempool's
  Fractal, TON Center v3's jetton listing, opBNB's own and PublicNode nodes'
  fee history, Kava's, Saga's and BandChain's PublicNode or own searches,
  Babylon's two gateways' `fee`, and 1rpc on Arbitrum, OP, Avalanche,
  Hyperliquid and Linea. Solana's PublicNode and ZAN's Sui testnet pass the
  narrower claims they have made since.
- **New failures.** 1rpc's Ethereum route answers HTTP 301, 410 "This
  endpoint has been discontinued" (naming gateway.lavanet.xyz) and 402 "no
  longer available" (naming gateway.fm). 0xrpc.io, Mordor's route, no longer
  resolves. LOBSTR's Horizon, zelcore's Dash Blockbook and Kava's own REST
  answer errors to every request, and Dymension's crouton now prunes below
  the sample's height. UniSat's Fractal refused the sample transaction, and
  XRPL altnet's `account_tx` listed none for an active account. The probe
  found no sample on Merlin, BSV testnet, Kaspa or Peercoin testnet.
- **Still failing.** Monad's "screening unavailable", PublicNode's archive
  receipts (OP's too now), NearBlocks' pages without `meta` (mainnet's too
  now), BNB testnet's zero-priced fee history, TronGrid's rate limit, and
  dcrdata's TLS refusals, as on 2026-11-26.

### Not settled here

- The probe has no `staking` check for Cosmos REST or Koios.
- The probe finds no sample on quiet test networks (Algorand, Filecoin
  Calibration, VeChain, 0G Galileo), whose claims rest on the 2026-11-30
  network checks and reads, nor on Merlin.
- What the catalog does about the failing endpoints is not decided here.

## Babylon Genesis staking routes, 2026-12-09

Checked: 2026-12-09, with GETs only and no credentials, against both built-in
Babylon Genesis gateways, `babylon-rest.publicnode.com` and
`api.babylon.validatus.com`, for the `staking` claim a Bitcoin stake's
registration and positions read (the capability probe stops at a registry
pattern that no longer matches, so this ran on its own).

Both answered alike, at Babylon height 5292242 (chain id `bbn-1`):

- `/babylon/btclightclient/v1/tip`: Bitcoin block 979483.
- `/babylon/btcstaking/v1/params/btc_height/979483`: `{params, version}`,
  version 5, the same parameters `/params/5` gives: a committee of 9 with
  quorum 6, stakes of 500,000 to 500,000,000,000 sat for exactly 64,000
  blocks, unbonding 301 blocks for 9,600 sat, slashing rate 0.001, and an
  allow list that expired at Babylon block 139,920.
- `/babylon/btcstaking/v1/finality_providers`: 133 providers;
  `/babylon/finality/v1/finality_providers/5292232`, ten blocks back: 18 in
  the active set, all unjailed with voting power; one provider read by its
  key under `/finality_providers/{key}/finality_provider`.
- `/babylon/btcstaking/v1/btc_delegation/{staking txid}`: the delegation in
  `core/tests/fixtures/babylon-staking.json`'s `captured` section, `ACTIVE`,
  with the same staking transaction; an unknown staking txid is HTTP 500,
  code 1102, "the BTC delegation is not found", which core reads as no
  delegation.

Through core, `spectra --json staking validators --chain bitcoin` listed the
same 18 providers, the most powerful first, each with the 500,000 sat
minimum.

## UniSat Open API for Bitcoin's networks, 2026-12-09

Checked: 2026-12-09, with GETs only and no credentials: the capability
probe's UniSat check, given an `ordinals` check (an address's
`inscription-utxo-data`, `runes/balance-list` and `brc20/summary`), and
core's network check (`spectra --json endpoints probe --chain …`).

**Bitcoin, Testnet 3 and Testnet 4.** `open-api.unisat.io`,
`open-api-testnet.unisat.io` and `open-api-testnet4.unisat.io` answered
every request keyless: each sample transaction confirmed, each sample
address's inscription, rune and BRC-20 lists with code 0 and none listed,
and block 1 (each test network's genesis) as the network's own.

**Signet.** `open-api-signet.unisat.io` answered HTTP 403, code `-2004`,
"exceeded the request limit for unauthenticated requests", to the first
request of the check and to one more a minute later, while Testnet 4 answered
HTTP 200. With no answer from its Ordinals indexer a Signet send is refused.

**Fractal Bitcoin.** Core verified the network; the probe found no sample
address on Fractal's mempool, so `ordinals` is unchecked.

## Explorer NFT inventories and approval logs, 2026-12-03

Checked: 2026-12-03, with GETs and node reads
only.

**NFT inventory.** Each Blockscout explorer of Chiliz, Manta Pacific, Metis,
Flare, MegaETH, Merlin and Somnia answered
`/api/v2/addresses/{address}/nft?type=ERC-721%2CERC-1155` for
`0x…0001` with HTTP 200 and an `items` list. Chiliz, Manta Pacific, Flare,
MegaETH and Merlin listed holdings, each item carrying the fields core reads
(`token.address_hash`, `token_type`, `id`, `value`) and a `next_page_params`
cursor; Metis and Somnia answered an empty list with a null cursor.

**Approval logs.** Routescan's Etherscan-compatible `getLogs`
(`module=logs&action=getLogs`, an `Approval` topic and an owner) answers at
most 100 rows unless given an `offset`. For one Avalanche Fuji owner it
answered 100 rows (blocks 61,176,738 to 61,769,938); with `page=1&offset=1000`
it answered all 160, through block 62,021,864. Core asked for no offset and
read anything under 1,000 rows as the whole list, so an owner with more than
100 approvals had the rest left out and the list called complete. It now asks
for `page=1&offset=1000`. Flare's Blockscout answered the same 2 rows with and
without those parameters, and MegaETH's the same empty answer. On Avalanche
and Mantle, Routescan returned approvals the node's `eth_getLogs` showed; one
mined seconds before the query was not yet indexed.

## Cosmos node retention — 2026-11-29

Checked: 2026-11-29.

Which blocks each built-in Cosmos history node keeps, and what core reads
from them once it reads a history from the node that keeps the most. The
readings were taken on 2026-11-29 with curl,
without keys, using the sample addresses of the 2026-11-26 endpoint audit
([capabilities.json](capabilities.json)). Every request
was a GET of `/cosmos/base/tendermint/v1beta1/blocks/{height}` or
`/cosmos/tx/v1beta1/txs`; nothing was broadcast.

### What each node keeps

`blocks/1` at 11:26:24, then the block each pruned node named, and the next
where that one was missing. "First served" is the first block the node
answered; ★ marks the node core now reads.

| Network | Node | `blocks/1` | First served | Its time |
|---|---|---|---|---|
| Cosmos Hub | `cosmos-rest.publicnode.com` ★ | lowest 32841442 | 32841442 | 2026-09-06T06:59:04Z |
| | `cosmos-api.polkachu.com` | lowest 32071998 | none of 32071998–32071999 (33180944 by bisection) | (2026-09-29T17:15:46Z) |
| Celestia | `public-celestia-lcd.numia.xyz` ★ | block 1 | 1 | 2023-10-31T14:00:00Z |
| dYdX | `dydx-rest.publicnode.com` ★ | lowest 101862601 | 101862601 | 2026-08-17T10:14:48Z |
| | `dydx-api.polkachu.com` | lowest 101038001 | none of 101038001–101038002 (102505104 by bisection) | (2026-08-22T14:58:45Z) |
| | `dydx-rest.kingnodes.com` | lowest 111372001 | 111372001 | 2026-10-27T23:59:01Z |
| Terra | `terra-rest.publicnode.com` ★ | lowest 22711258 | 22711258 | 2026-09-06T06:14:04Z |
| | `terra-api.polkachu.com` | lowest 15601678 | none of 15601678–15601679 (22638832 by bisection) | (2026-09-01T10:50:22Z) |
| Kava | `api.data.kava.io` ★ | block 1 | 1 | 2022-05-25T17:00:00Z |
| | `kava-rest.publicnode.com` | lowest 22715930 | 22715930 | 2026-09-24T08:12:14Z |
| | `kava-api.polkachu.com` | lowest 22444194 | 22444194 | 2026-09-06T07:28:57Z |
| Injective | `injective-rest.publicnode.com` ★ | lowest 190916661 | 190916661 | 2026-11-08T20:05:54Z |
| | `injective-api.polkachu.com` | lowest 192110497 | 192110498 | 2026-11-17T10:29:11Z |
| | `sentry.lcd.injective.network` | lowest 193741216 | pruned again: 193741217 named | — |
| Akash | `akash-rest.publicnode.com` ★ | lowest 26980292 | 26980292 | 2026-05-25T11:43:09Z |
| | `akash-api.polkachu.com` | lowest 28448000 | 28448001 | 2026-09-02T17:27:30Z |
| | `api.akashnet.net` | lowest 29652715 | 29652715 | 2026-11-24T01:24:56Z |
| | `rest-akash.ecostake.com` | lowest 28354547 | 28354548 | 2026-08-27T08:41:31Z |
| Babylon | `babylon-rest.publicnode.com` ★ | lowest 4893674 | 4893674 | 2026-10-26T22:13:18Z |
| | `api.babylon.validatus.com` | lowest 4996968 | 4996968 | 2026-11-07T08:28:47Z |
| Osmosis | `lcd.osmosis.zone` | lowest 76086181 | 76086181 | 2026-11-25T11:59:52Z |
| | `osmosis-rest.publicnode.com` ★ | lowest 75354961 | 75354961 | 2026-11-17T11:44:40Z |
| | `osmosis-api.polkachu.com` | lowest 75436613 | 75436613 | 2026-11-18T08:59:51Z |
| Dymension | `dymension-api.polkachu.com` | lowest 21271501 | 21271501 | 2026-06-15T17:43:22Z |
| | `api.dymension.nodestake.org` | lowest 24656501 | 24656501 | 2026-11-24T22:33:33Z |
| | `dymension-mainnet-api.crouton.digital` ★ | lowest 19904000 | 19904001 | 2026-05-11T19:18:47Z |
| Saga | `saga-rest.publicnode.com` | lowest 14255712 | 14255712 | 2026-10-27T09:07:48Z |
| | `saga-api.polkachu.com` ★ | lowest 13608500 | 13608501 | 2026-09-14T21:59:48Z |
| Allora | `allora-api.polkachu.com` ★ | lowest 9475000 | 9475001 | 2026-06-14T14:33:36Z |
| | `allora-api.mainnet.allora.network` | lowest 11921764 | 11921764 | 2026-11-16T16:50:49Z |
| BandChain | `band-api.polkachu.com` ★ | lowest 77685000 | 77685001 | 2026-11-10T06:54:49Z |
| | `laozi1.bandchain.org/api` | lowest 78883276 | 78883276 | 2026-11-25T14:50:18Z |

Every pruned node refused `blocks/1` with HTTP 500, code 2, "height 1 is not
available, lowest height is N". Seven nodes synced from a snapshot (Polkachu's
Injective, Akash, Saga, Allora and BandChain, Ecostake's Akash, Crouton's
Dymension) answered the block they named with HTTP 500, code 2, "nil Block",
and served the next.

Polkachu's Cosmos Hub, dYdX and Terra nodes answered "nil Block" for the
block they named, the next two and blocks up to a million above it; bisection
between the named block and the newest put the first block they serve 1.1, 1.5
and 7.0 million blocks above the one they name. Their index matches the blocks
they serve: for the Cosmos Hub sample their oldest hits were at 33185594
(sent) and 33184533 (received), 2026-09-29 and 30, where PublicNode's oldest
received hit was at 32845321, 2026-09-06. Ranked by the block it names, each
would have been read first.

### How fast a node's lowest block moves

`blocks/1` again at 11:45:29, 19 minutes later:

| Node | 11:26:24 | 11:45:29 |
|---|---|---|
| `laozi1.bandchain.org/api` | 78883276 | 78884308 (+1032) |
| `sentry.lcd.injective.network` | 193741216 | 193743104 (+1888) |
| `kava-rest.publicnode.com` | 22715930 | 22716131 (+201) |
| `band-api.polkachu.com` | 77685000 | 77685000 |
| `injective-rest.publicnode.com` | 190916661 | 190916661 |
| `lcd.osmosis.zone` | 76086181 | 76086181 |

BandChain's own node kept blocks from 78874715 between 08:30 and 09:10
([earlier record](#cosmos-history-on-pruned-nodes--2026-11-29)): it prunes about a block a
block, keeping some four days. Nodes synced from a snapshot keep their lowest
block until they are synced again.

### PublicNode answers from more than one backend

Eight `blocks/1` requests to `osmosis-rest.publicnode.com` a few seconds apart named 75356160 four times and 74907121 four times. Its Cosmos Hub
gateway answered the sample's sent search with `total` 2245 on page 1 and
5076 on page 45 within a minute.

### The sample addresses' searches

Page 1, 50 a page, newest first:

| Node | Sent | Received |
|---|---|---|
| `band-api.polkachu.com` | 108 hits, oldest page's oldest at 78313010 (2026-11-18T08:42:02Z) | 54 hits |
| `laozi1.bandchain.org/api` | 0 | 0 |
| `api.data.kava.io` | 175 hits, oldest at 2802 (2022-05-25) | 200 hits, oldest at 2725 |
| `dymension-mainnet-api.crouton.digital` | page 28 refused: "height 12837429 is not available, lowest height is 19904000" | page 32 refused naming 19904000 |
| `allora-api.polkachu.com` | page 1554 refused naming 9475000 | `total` 0 |

### Core against the live nodes

The CLI from this change, in a throwaway store per network, watching the
sample address and saving its history from every built-in node
(`history --save --pages N`), then reading `txs summary`, 11:43:55 to
11:44:41. The node read is the one whose first block's time the cut names;
on Kava only Kava Labs' node keeps block 1.

| Network | Read from | Pages | Stored | Read to the end | `truncatedHistory` |
|---|---|---|---|---|---|
| BandChain | Polkachu | 4 | 108 | yes | 2026-11-10T06:54:49Z |
| Kava | Kava Labs | 5 | 278 | yes | none |
| Injective | PublicNode | 3 (capped) | 200 | no | 2026-11-08T20:05:54Z |
| Cosmos Hub | PublicNode | 2 (capped) | 200 | no | 2026-09-06T06:59:04Z |
| Dymension | Crouton | 24 | 2060 | yes | 2026-05-11T19:18:47Z |
| Saga | Polkachu | 2 | 41 | yes | 2026-09-14T21:59:48Z |
| Akash | PublicNode | 4 | 174 | yes | 2026-05-25T11:43:09Z |
| Osmosis | PublicNode | 3 (capped) | 200 | no | 2026-11-12T11:45:01Z |

Osmosis's cut is the time of block 74907121, the lowest of PublicNode's
second backend. On Dymension the read met Crouton's refusal for a transaction
older than its blocks and ended both directions there. Before this change the
BandChain read took whichever node answered first; read from BandChain's own
it stored nothing and marked nothing.

## Cosmos history on pruned nodes — 2026-11-29

Checked: 2026-11-29.

The 2026-11-26 endpoint audit
([capabilities.json](capabilities.json)) found four
Cosmos REST gateways that failed a whole history search for an address with
transactions older than the blocks they keep. The readings below were taken
on 2026-11-29 with curl, without keys, using
that audit's sample addresses. Every request was a GET of
`/cosmos/tx/v1beta1/txs` or `/cosmos/base/tendermint/v1beta1/blocks/{height}`;
nothing was broadcast.

### A page holding a transaction the node can no longer date

The SDK dates each transaction a search returns by reading its block. A node
that indexes transactions older than the blocks it keeps refuses the whole
page with HTTP 500, naming its lowest block. Page 1, 50 a page, newest first:

| Node | Search | Answer |
|---|---|---|
| `sentry.lcd.injective.network` | `transfer.recipient='inj1lhgy5…v30qy'` | code 13, "height 193723414 is not available, lowest height is 193725267" |
| `kava-rest.publicnode.com` | `events=message.sender='kava1hgx0…m97sda'` | code 2, "height 22635798 is not available, lowest height is 22714249" |
| `saga-rest.publicnode.com` | `message.sender='saga1trhw…re2vh'` | code 13, "height 14242584 is not available, lowest height is 14254059" |

### The same page from the node's lowest block on

| Node | Bound | Answer |
|---|---|---|
| `sentry.lcd.injective.network` | `query=… AND tx.height>=193726000` | HTTP 200, 33 transactions, `total` 33, heights 193824682 to 193727380 |
| `kava-rest.publicnode.com` | a second `events=tx.height>=22715000` (SDK 0.47 joins `events` with AND) | HTTP 200, 26 transactions, `total` 26 |
| `saga-rest.publicnode.com` | `query=… AND tx.height>=14255000` | HTTP 400 from PublicNode's proxy: "Please specify tx.height with strict equality" |

### Past the last page

A node pages over index hits, which `total` counts, and answers pages
shorter than asked for: Polkachu's and PublicNode's Injective gateways
answered 17 or 18 transactions a page for the Injective sample, with `total`
5391 and 12195. One page past the last is refused rather than answered empty:

| Node | Page | Answer |
|---|---|---|
| `injective-api.polkachu.com` | 109 (`total` 5391, 108 pages) | code 13, "failed to search for txs: page should be within [1, 108] range, given 109" |
| `sentry.lcd.injective.network` | 2 of the bounded search above | code 13, "… page should be within [1, 1] range, given 2" |
| `api.data.kava.io` | 5 (`total` 175) | code 2, "page should be within [1, 4] range, given 5" |

Before this change only an empty page ended a direction, so reading a Cosmos
history to its end failed on its last request.

### Lowest kept blocks

`blocks/1` names a pruned node's lowest block in the same words: Injective's
own node 193725288 (its block 193726284, read at its lowest moments later, is
dated 2026-11-28T16:08:58Z, about 17 hours back), BandChain's own 78874715,
Polkachu's BandChain 77685000. Kava Labs' node answers block 1. Injective's
lowest block moved by about one a block between requests a minute apart.

### BandChain's own node

On 2026-11-26 `laozi1.bandchain.org` kept blocks from 78655529 and refused the
sample's sent search for height 78653659. On 2026-11-29 it keeps blocks from
78874715 and indexes nothing older: it answered the sample address
`band153znf…r9crz0f6v` with no transactions in either direction, without an
error, where `band-api.polkachu.com` answered 108 sent hits (pages of 50, 50
and 8, the oldest at height 78313010) and 54 received. A search there is cut
with nothing to say so; [OPEN-ITEMS](../../docs/OPEN-ITEMS.md) holds the remaining
work.

### Core against the live nodes

The CLI from this change, in a throwaway store, watching each sample address
and saving its history from one node only (`history --save --endpoint`),
then reading `txs summary`:

| Node | Pages | Stored | Read to the end | Failed reads | `truncatedHistory` |
|---|---|---|---|---|---|
| `sentry.lcd.injective.network` | 11 | 213 | yes | 0 | 2026-11-28T16:32:13Z |
| `kava-rest.publicnode.com` | 1 | 40 | yes | 0 | 2026-09-24T06:04:56Z |

On Injective the received direction met the node's lowest block on the
first pass (marked 16:31:54) and the sent one on the eleventh page, by when
the node had pruned further. Before this change both nodes failed the read
on its first page.

## Every built-in endpoint, 2026-11-26

Checked: 2026-11-26.

Each endpoint in `core/data/endpoints.toml` checked twice, read-only and
without credentials: by core itself for its network, and by an independent
probe for every capability it claims. The catalog, core's routing and the
decoders that misread live answers were corrected from what was found; this
record is the state after those corrections. Nothing was signed. A broadcast
route was checked by submitting a payload that decodes to no transaction (a
single zero byte in the route's encoding), which a service refuses before it
could relay anything.

| File | What it holds |
|---|---|
| `identity.json` | `spectra endpoints probe --json` over every network: each endpoint asked its network through its API's client (`api::network::verify_network`), or, where its API cannot say, read through that API. |
| `capabilities.json` | `python3 -B notes.md/probe`: per endpoint, each claimed capability exercised with the requests Spectra's adapter makes, checking the fields it reads, against a sample address, token and transaction derived from the network itself. |
| `baseline-probe.json` | The same command before this change: the health probe as it was, which asked some APIs their network and others only for an answer. |
| `probe/` | The probe: `common.py` (HTTP with Spectra's user agent, results), one module per API family (`evm.py`, `utxo.py`, `accounts_a.py`, `accounts_b.py`), `__main__.py` (runs every row, two requests per host at a time). |

Run both again from the repository root:

```sh
cargo run -p spectra_cli -- --data-dir "$(mktemp -d)" --json endpoints probe > identity.json
python3 -B notes.md/probe --out capabilities.json
```

### Results

`identity.json`: 295 endpoints on 126 networks. 227 answered as
their network, 44 answered through an API that cannot name its network, and
24 failed: 1rpc's 18 (its quota, below), BlockCypher's four and TronGrid's
node (HTTP 429), and Somnia's explorer, asked about the zero address. Five
networks have no built-in endpoint: Blast and the BCH, DOGE, DCR and DASH
test networks.

`capabilities.json`: 235 of the 295 endpoints passed every claim;
of 1,396 claimed capabilities, 1,226 passed, 151 failed and 19 were unchecked.
The 60 endpoints with a failure:

| Cause | Endpoints |
|---|---|
| 1rpc's usage limit, reached by this audit | 18 |
| gRPC (lightwalletd), Litecoin's peer-to-peer protocol and Hedera's consensus nodes: core's probe only | 9 |
| PublicNode: an archive or indexed request needs a personal token | 6 |
| BlockCypher's and TronGrid's keyless rate limits, reached by this audit | 6 |
| A pruned Cosmos node's history search (Injective, BandChain, Kava, Saga) | 4 |
| No sample the probe could use (Starknet, BNB and Optimism testnets' tokens) | 4 |
| A sample artifact: a multisig sender on Babylon, a tip a block behind on Fractal, TON's jetton listing a moment behind | 4 |
| Rate limits misread as missing pagination (NearBlocks) | 2 |
| opBNB's fee history prices a transfer at zero, which core refuses | 2 |
| Monad: "screening unavailable" to the undecodable broadcast | 2 |
| Timeouts (dcrdata's UTXO route, Allora's search) | 2 |
| ZAN's Sui testnet balances | 1 |

Rows narrowed after this run on its evidence: Solana's PublicNode (`staking`,
which needs `getProgramAccounts`) and ZAN's Sui testnet (`balance`,
`token-discovery`).

### Findings the catalog encodes

- **Removed.** Arbitrum's, Base's, Polygon's and Arbitrum Sepolia's
  Blockscout instances answered every client, Spectra's user agent and curl's
  alike, with a Cloudflare challenge (HTTP 403). Routescan answered "chain not
  supported" for Plasma and Blast. Blast's own RPC dropped the TLS handshake
  and PublicNode's answered "unsupported platform", so Blast has no built-in
  endpoint. PolkaChu's Babylon gateway answered HTTP 502 on every request over
  about two hours. xray's Koios preprod route answered 404; Koios' own
  `preprod.koios.rest` replaces it and passed every capability.
- **Claims narrowed.** Solana's PublicNode demands a personal token for
  `getTokenAccountsByOwner`. HyperEVM testnet's dRPC refuses batches of more
  than three calls on its free plan. mempool.emzy.de's testnet4 and signet
  serve no address routes (nginx 404). XRPL Labs' testnet node keeps the
  latest ~1,300 ledgers (altnet keeps all from 7). TON Center's testnet v2 has
  had no archive workers (HTTP 542) through the day. ZAN's Sui testnet errs on
  `balance`. NearBlocks' testnet answers holdings pages without pagination
  metadata.
- **`fee` where none is read.** A TON transfer's fee is the registry's and its
  jetton balances are TON Center v3's; Bitcoin Cash, Bitcoin Gold, Dash,
  Dogecoin, Peercoin, Decred and Kaspa sends pay the registry's fee, and the
  Kaspa and Insight adapters make no fee request. Those rows no longer claim
  `fee`, and those adapters no longer offer it.
- **Kept with limits.** 1rpc's free plan stopped answering the development machine on
  every network ("usage limit for your current plan") after the audit's first
  hour of requests; the baseline run passed all 18 of its
  endpoints. BlockCypher and TronGrid answered 429 once the audit's volume
  passed their keyless hourly limits, and dcrdata stopped accepting this
  machine's TLS handshakes after bursts over about three requests a second.
  PublicNode answers an archive-token error, not `null`, for the receipt of a
  hash it does not hold on Base, BNB, Polygon and Arbitrum, which a pending
  poll asks until the transaction is mined; Ethereum's answers `null`. The
  NodeStake Dymension and Saga gateways were down or 3,000 blocks behind for
  about an hour and caught up. Somnia's explorer answers `tokentx` for an
  ordinary address but not for the zero address the health probe asks. Monad's
  nodes answered the undecodable broadcast with "screening unavailable".
  Pruned Cosmos nodes (Injective's and BandChain's own) fail a history search
  whole for an address with transactions older than the blocks they keep.

### Findings core encodes

Live answers core misread, each confirmed by hand against the service and
now a test in core:

- Blockscout's and Routescan's `tokentx` rows carry no `logIndex`, which the
  decoder required: every EVM token history page failed but on Metis, Merlin
  and Somnia.
- proxyd refuses a JSON-RPC batch of more than 10 calls on Optimism's,
  Unichain's, X Layer's and Scroll's own nodes; core sent up to 50.
- Every Horizon answers a JSON submission with HTTP 415 and takes `tx`
  form-encoded: no Stellar transaction could be submitted.
- Version 1 transactions are on Solana mainnet; a node refuses one to a
  request that supports version 0 only.
- Koios 1.4 writes no `valid_contract` in `tx_info`; a transaction's phase-2
  result is per Plutus contract under `_scripts`, none for a plain transfer.
- ICP Rosetta's `/construction/preprocess` answers no `options` for a
  transfer, which core required before asking `/construction/metadata`.
- Asset Hub's `NominationPoolsApi_pending_rewards` returns a bare `Balance`
  (16 zero bytes for an account in no pool), not an `Option`.
- api.kaspa.org leaves a script version of 0 out of a UTXO.
- dcrdata writes an output's `value` as a JSON number.
- zelcore's Bitcoin Cash Blockbook refuses a bare CashAddr payload and names
  every input and output by its prefixed CashAddr, never the legacy form a
  Spectra wallet derives.
- mempool.space instances page an address's confirmed history by 50, where
  Blockstream's Esplora pages by 25.
- Ethereum Classic's and Mordor's CoreGeth nodes write no base fee in a block:
  London is not active, and only legacy transactions are taken.
- BandChain refused a simulation whose `timeout_height` was the next block.

Core also asks every endpoint its network through the client of the API it
speaks (`api::network::verify_network`); before, the health probe passed
Solana, NEAR, XRP Ledger, Stellar, Cardano, Aptos, Tron, TON, ICP Rosetta and
Bitcoin-family endpoints on any answer.

### Not settled here

- Zebra 7.0.0 nodes report Zcash consensus branch `0x77190ad9` at height
  3,613,715, which `zcash_protocol` 0.10.6 does not know: core refuses Zcash
  sends until its crates follow the upgrade (`OPEN-ITEMS.md`).
- `lightwalletd` (gRPC) and `litecoin-p2p` (Litecoin's peer-to-peer protocol)
  are checked by core's own probe only; the HTTP probe marks them unchecked.
  So are the Hedera consensus nodes behind the mirror's address book.
- opBNB's and BNB testnet's fee history sometimes prices a transfer at zero
  (a zero base fee and a zero lowest tip), which core refuses as an invalid
  EIP-1559 fee (`OPEN-ITEMS.md`).
- Starknet and Solana devnet yielded no sample the probe could use; core's
  identity check passed on both.

## Sui GraphQL evidence — 2026-11-24

Checked: 2026-11-24.

Spectra read Sui through JSON-RPC until this date, from five mainnet
endpoints and one testnet endpoint. The readings below were taken on
2026-11-24 (UTC) without API keys. Every request was a read; no transaction
was executed on either network.

### The JSON-RPC endpoints

Each endpoint was asked `sui_getChainIdentifier`,
`sui_getLatestCheckpointSequenceNumber`, `suix_getBalance`,
`suix_getAllBalances`, `suix_getCoins`, `suix_getCoinMetadata`,
`suix_getReferenceGasPrice`, `suix_queryTransactionBlocks`,
`suix_getLatestSuiSystemState`, `suix_getStakes` and
`sui_dryRunTransactionBlock`: the reads behind verification, balance, token
balance and discovery, fee, history and token history, staking and
simulation. `sui_executeTransactionBlock`, the broadcast, was not sent.

| Endpoint | Network | Every method answered |
|---|---|---|
| `https://sui-rpc.publicnode.com` | mainnet | HTTP 200, error -32000 "Sui JSON-RPC endpoint has been deprecated. Please use the gRPC endpoint instead" |
| `https://sui-mainnet-endpoint.blockvision.org` | mainnet | HTTP 404, error -32601 "Sui JSON-RPC has been deprecated. Please migrate to gRPC", or HTTP 429 |
| `https://sui.blockpi.network/v1/rpc/public` | mainnet | HTTP 404, empty body |
| `https://rpc-mainnet.suiscan.xyz` | mainnet | HTTP 404, empty body |
| `https://1rpc.io/sui` | mainnet | HTTP 404, error -32603 "Internal error" |
| `https://sui-testnet-rpc.publicnode.com` | testnet | HTTP 200, error -32000, as publicnode's mainnet |

Mysten's own fullnodes (`fullnode.mainnet.sui.io`, `fullnode.testnet.sui.io`)
answer every method with -32601 "JSON-RPC on public fullnodes has been
deprecated. Please migrate to gRPC or GraphQL endpoints". Every Sui
capability the catalog claimed (balance, history, token history, token
balance, token discovery, fee, broadcast, verification and staking) failed on
both networks.

### GraphQL or gRPC

Sui's gRPC API (`sui.rpc.v2`) serves objects, balances, coin metadata,
epochs, simulation and execution, but lists no transactions by address, so
history and token history need GraphQL either way. Sui GraphQL serves all
of them in one API over HTTP and JSON, which core's HTTP transport and the
loopback fixtures already speak.

Keyless GraphQL endpoints that answered (`chainIdentifier`, `checkpoint`,
`epoch`):

| Endpoint | Network | Chain identifier |
|---|---|---|
| `https://graphql.mainnet.sui.io/graphql` | mainnet | `4btiuiMPvEENsttpZC7CZ53DruC3MAgfznDbASZ7DR6S` |
| `https://api.zan.top/public/sui-mainnet/graphql` | mainnet | `4btiuiMPvEENsttpZC7CZ53DruC3MAgfznDbASZ7DR6S` |
| `https://graphql.testnet.sui.io/graphql` | testnet | `69WiPg3DAQiwdxfncX6wYQ2siKwAe6L9BZthQea3JNMD` |
| `https://api.zan.top/public/sui-testnet/graphql` | testnet | `69WiPg3DAQiwdxfncX6wYQ2siKwAe6L9BZthQea3JNMD` |

The chain identifier is the digest of checkpoint zero, which
`checkpoint(sequenceNumber: 0)` confirmed on all four. Ankr's
`rpc.ankr.com/sui_graphql` refused without a key; BlockPi's and publicnode's
hosts served no GraphQL path tried. Sui's provider list
(docs.sui.io, "RPC and Data Providers") names the others as keyed services.

Mysten's mainnet `serviceConfig`: `maxQueryNodes` 300, `maxQueryDepth` 20,
`maxPageSize` 50 for `Address.transactions`, `Address.objects`,
`Address.balances`, `ValidatorSet.activeValidators` and
`TransactionEffects.balanceChanges` (default 20 for the last),
`queryTimeoutMs` 40,000, `mutationTimeoutMs` 74,000. Epoch 1322's reference
gas price was 100 MIST on mainnet; testnet's epoch 1294, 1000.

### Shapes read

- A `Balance` has `totalBalance`, `coinBalance` and `addressBalance`, the
  first the sum of the other two. Mainnet addresses hold funds in the address
  balance: `0x7ab9a6a7…71cec` held 365,791,576.507 SUI, of which
  4,888,007 SUI in coin objects; `0xac5bceec…3c33c` held 287,396 units of
  USDC, 2,072 in coin objects.
- `UInt53` fields (versions, sequence numbers, gas costs, epoch ids) are JSON
  numbers; `BigInt` fields (balances, amounts, the gas price) and Move `u64`
  fields in object contents (`principal`, `stake_activation_epoch`,
  `commission_rate`, `sui_balance`) are strings.
- Addresses and types come in their 64-digit form
  (`0x0000…0002::sui::SUI`); the `type` filter of `Address.objects` takes
  the short form, and `0x2::coin::Coin` matches every `Coin<T>`.
- A `TransactionEffects.timestamp` is ISO 8601 with milliseconds.
- `simulateTransaction` takes `{"bcs": {"value": <base64 TransactionData>}}`;
  an input object at a stale version is a GraphQL error (`BAD_USER_INPUT`),
  an execution failure a `FAILURE` status with `executionError.message`.
- `transactionEffects(digest:)` of an unknown digest is `null`.
- The active validator set had 123 validators on mainnet, three pages.
  `StakedSui` contents carry `pool_id`, `stake_activation_epoch` and
  `principal`, and no reward estimate.

### Reads through the CLI

Against the built-in endpoints only, in a scratch data directory, with the
binary built from this change:

| Command | Result |
|---|---|
| `endpoints probe --chain sui`, `--chain sui-testnet` | all four reachable; "Sui network verified at checkpoint 348930599" |
| `balance` of `0xac5bceec…3c33c` | 0.665407099 SUI |
| `history` of the same | SUI and token transfers, newest first, token amounts in their own decimals (CETUS, HAEDAL, USDC) |
| `token discover` of the same | its token types with balances |
| `wallet objects` of the same | coin objects per type (1,920 USDC objects) |
| `staking validators --chain sui` | 123 validators |
| `staking positions` of `0xb52b5333…408c3` | one active `StakedSui` position, its validator active, reward unknown |
| `balance`, `history`, `token discover` of testnet `0x35bc3c3d…06d7a` | 1.44101624 tSUI; token transfers |
| `send build` of 0.1 SUI from `0xac5bceec…3c33c` (watched) | a prepared transfer at gas price 100 and budget 0.01 SUI, never signed; its bytes simulated `SUCCESS` on both mainnet endpoints (computation 100,000, storage 1,976,000, rebate 987,901 MIST) |
| `send build` with only `api.zan.top/sui-testnet/graphql` configured for mainnet | refused: "Sui endpoint is on the wrong network" |
