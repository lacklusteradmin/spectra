# Cosmos history on pruned nodes — 2026-11-29

The 2026-11-26 endpoint audit
([capabilities.json](endpoints-2026-11-26/capabilities.json)) found four
Cosmos REST gateways that failed a whole history search for an address with
transactions older than the blocks they keep. The readings below were taken
on 2026-11-29 between 08:30 and 09:10 UTC with curl, without keys, using
that audit's sample addresses. Every request was a GET of
`/cosmos/tx/v1beta1/txs` or `/cosmos/base/tendermint/v1beta1/blocks/{height}`;
nothing was broadcast.

## A page holding a transaction the node can no longer date

The SDK dates each transaction a search returns by reading its block. A node
that indexes transactions older than the blocks it keeps refuses the whole
page with HTTP 500, naming its lowest block. Page 1, 50 a page, newest first:

| Node | Search | Answer |
|---|---|---|
| `sentry.lcd.injective.network` | `transfer.recipient='inj1lhgy5…v30qy'` | code 13, "height 193723414 is not available, lowest height is 193725267" |
| `kava-rest.publicnode.com` | `events=message.sender='kava1hgx0…m97sda'` | code 2, "height 22635798 is not available, lowest height is 22714249" |
| `saga-rest.publicnode.com` | `message.sender='saga1trhw…re2vh'` | code 13, "height 14242584 is not available, lowest height is 14254059" |

## The same page from the node's lowest block on

| Node | Bound | Answer |
|---|---|---|
| `sentry.lcd.injective.network` | `query=… AND tx.height>=193726000` | HTTP 200, 33 transactions, `total` 33, heights 193824682 to 193727380 |
| `kava-rest.publicnode.com` | a second `events=tx.height>=22715000` (SDK 0.47 joins `events` with AND) | HTTP 200, 26 transactions, `total` 26 |
| `saga-rest.publicnode.com` | `query=… AND tx.height>=14255000` | HTTP 400 from PublicNode's proxy: "Please specify tx.height with strict equality" |

## Past the last page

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

## Lowest kept blocks

`blocks/1` names a pruned node's lowest block in the same words: Injective's
own node 193725288 (its block 193726284, read at its lowest moments later, is
dated 2026-11-28T16:08:58Z, about 17 hours back), BandChain's own 78874715,
Polkachu's BandChain 77685000. Kava Labs' node answers block 1. Injective's
lowest block moved by about one a block between requests a minute apart.

## BandChain's own node

On 2026-11-26 `laozi1.bandchain.org` kept blocks from 78655529 and refused the
sample's sent search for height 78653659. On 2026-11-29 it keeps blocks from
78874715 and indexes nothing older: it answered the sample address
`band153znf…r9crz0f6v` with no transactions in either direction, without an
error, where `band-api.polkachu.com` answered 108 sent hits (pages of 50, 50
and 8, the oldest at height 78313010) and 54 received. A search there is cut
with nothing to say so; [OPEN-ITEMS](../OPEN-ITEMS.md) holds the remaining
work.

## Core against the live nodes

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
