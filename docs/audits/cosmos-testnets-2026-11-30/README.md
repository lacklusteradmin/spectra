# Three Cosmos SDK test networks, 2026-11-30

Read-only checks behind the Cosmos Hub, Osmosis and Injective test networks
in the registry (`core/src/registry/cosmos.rs`) and their `cosmos-rest`
endpoints. Nothing was signed or broadcast; a simulation carried no
signature. The mainnets' facts are in
[cosmos-2026-11-24](../cosmos-2026-11-24/README.md).

| File | What it holds |
|---|---|
| `network-facts.json` | Per network: chain id and the source naming it live, software and SDK version from `node_info`, bech32 prefix and coin type, the public-key type a live `MsgSend` carries, fee denomination and decimals, chain-registry gas prices and the one chosen, the fee market's live answer. Per endpoint (11 checked): `node_info`, the newest block and the block 1,000 before it, the lowest block kept, `auth` and `bank` parameters, the node's `minimum_gas_price`, the fee-market route. |
| `client-probes.json` | Every catalogued endpoint read through the Spectra CLI built with these networks: `history --endpoint` and `send build --endpoint` (newest block's chain id, account, spendable balance, simulation, fee market, an unsigned 1-unit self-send with a memo) for a watched address, and the balance route. |

## Findings the registry encodes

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
  [testnet-faucets-2026-11-30.json](../testnet-faucets-2026-11-30.json). The
  Hub's, which its testnet README names, is an HTTP endpoint rather than a
  form: `/request?address=…&chain=provider`.
