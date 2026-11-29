# Cosmos node retention — 2026-11-29

Which blocks each built-in Cosmos history node keeps, and what core reads
from them once it reads a history from the node that keeps the most. The
readings were taken on 2026-11-29 between 11:26 and 11:46 UTC with curl,
without keys, using the sample addresses of the 2026-11-26 endpoint audit
([capabilities.json](endpoints-2026-11-26/capabilities.json)). Every request
was a GET of `/cosmos/base/tendermint/v1beta1/blocks/{height}` or
`/cosmos/tx/v1beta1/txs`; nothing was broadcast.

## What each node keeps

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

## How fast a node's lowest block moves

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
([earlier record](cosmos-history-2026-11-29.md)): it prunes about a block a
block, keeping some four days. Nodes synced from a snapshot keep their lowest
block until they are synced again.

## PublicNode answers from more than one backend

Eight `blocks/1` requests to `osmosis-rest.publicnode.com` a few seconds apart
at 11:45 named 75356160 four times and 74907121 four times. Its Cosmos Hub
gateway answered the sample's sent search with `total` 2245 on page 1 and
5076 on page 45 within a minute.

## The sample addresses' searches

Page 1 at 11:28, 50 a page, newest first:

| Node | Sent | Received |
|---|---|---|
| `band-api.polkachu.com` | 108 hits, oldest page's oldest at 78313010 (2026-11-18T08:42:02Z) | 54 hits |
| `laozi1.bandchain.org/api` | 0 | 0 |
| `api.data.kava.io` | 175 hits, oldest at 2802 (2022-05-25) | 200 hits, oldest at 2725 |
| `dymension-mainnet-api.crouton.digital` | page 28 refused: "height 12837429 is not available, lowest height is 19904000" | page 32 refused naming 19904000 |
| `allora-api.polkachu.com` | page 1554 refused naming 9475000 | `total` 0 |

## Core against the live nodes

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
