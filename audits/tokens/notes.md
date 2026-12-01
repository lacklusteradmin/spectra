# Token checks: notes

What each token check found and decided, newest first. The tables and per-deployment
data are in [README.md](README.md) and the JSON files beside it.

## Thirty-one tokens added on 2026-12-01

Checked: 2026-12-01.

After the [2026-11-30 additions](#thirty-three-tokens-added-on-2026-11-30),
32 more tokens CoinGecko ranked among its 500 largest on 2026-11-30, each
worth $37 million to $136 million and deployed on networks the catalog holds
tokens on, were checked: established DeFi and infrastructure tokens such as
FLUID, CVX, YFI, SUSHI, ZRX and LPT, newer ones such as ZAMA, MET and 2Z, and
three memecoins. Thirty-one are added, with 83 deployments; Enjin Coin is
not, because its ERC-20 is a legacy form Enjin has migrated away from.

**Each added deployment is named, at its exact identifier, by its issuer or
by the official list of the bridge that mints it, and is a live token on its
network with the decimals the catalog gives it, read at a fixed block. 25 of
the 31 tokens draw their issuer's own mark; the other six draw the letter
mark.**

### Evidence

- [Identity sources](sources.json): for each added deployment, the issuer's
  or bridge operator's list, a verbatim excerpt naming the identifier, and
  who mints it. 93 of the 162 source entries are GitHub files pinned to a
  commit; the rest are live pages read on 2026-11-30 or 2026-12-01.
- [Chain reads](reads.json): for 104 deployments, the 83 added and 21 read
  and left out, the chain ID, bytecode, decimals, name, symbol and supply from
  a built-in endpoint of each network, with a rough value from supply and
  price.
- [Left out](excluded.json): 95 candidate deployments and why each was not
  added.
- [Icon sources](../icons/icons.json): where each of the 25 new icons comes from, its
  terms, the source's SHA-256 and the layout onto the library's disc; and why
  the other six tokens have none.

### Additions

| Token | Networks | Sources |
| --- | --- | --- |
| FLUID | ethereum, arbitrum, base, plasma, solana, polygon | `Instadapp/fluid-contracts-public`; Fluid governance; Chainlink CCIP directory; Polygon token list |
| CVX | ethereum, arbitrum, polygon | docs.convexfinance.com; Arbitrum and Polygon token lists |
| YFI | ethereum, polygon, base, arbitrum | `yearn/yearn-devdocs`; Arbitrum token list |
| COW | ethereum, arbitrum, base, bnb | `cowprotocol/docs` |
| SUSHI | ethereum, polygon, arbitrum, optimism, avalanche, robinhood-chain, base, katana | `sushi-labs/sushi`; Superchain, Avalanche Bridge and Katana token lists |
| ZRX | ethereum, optimism, base, polygon | `0xProject/protocol`; Superchain and Polygon token lists |
| SYRUP | ethereum, base | `maple-labs/address-registry` |
| RSR | ethereum, base, arbitrum, bnb | docs.reserve.org; `reserve-protocol` repositories |
| LPT | ethereum, arbitrum | docs.livepeer.org; `livepeer/arbitrum-lpt-bridge` |
| ARKM | ethereum | Arkham's governance Snapshot space; Arkham's AIP 1 announcement (archived) |
| NMR | ethereum | `numerai/docs`; `erasureprotocol/NMR` |
| GLM | ethereum, polygon | `golemfactory/golem-docs`; `golemfactory/yagna`; golem.network |
| AIOZ | ethereum, bnb | AIOZ's proof-of-assets post |
| TRAC | ethereum, base | `OriginTrail/dkg-docs`; Superchain token list |
| ZEN | base | docs.horizen.io; `HorizenOfficial/horizen-docs` |
| AXL | ethereum, bnb, polygon, avalanche, arbitrum, optimism, base, hyperliquid | Axelar's asset API (docs.axelar.dev's Assets table); `axelarnetwork/axelar-configs` |
| KAITO | base | Kaito's MiCA white paper, linked from docs.kaito.ai |
| ZAMA | ethereum, bnb, hyperliquid, solana | `zama-ai/protocol-apps`; `zama-ai/protocol-registry` |
| VSN | ethereum, arbitrum | Chainlink CCIP directory; vision.now |
| KNTQ | hyperliquid, base | kinetiq.xyz; Chainlink CCIP directory |
| MET | solana | `MeteoraAg/docs`; docs.meteora.ag |
| DBR | solana | docs.debridge.com; debridge.foundation |
| ICNT | ethereum, base | docs.icn.global |
| 2Z | solana | doublezero.xyz |
| ATH | ethereum, arbitrum | docs.aethir.com |
| IO | solana | io.net's staking app (cloud.io.net) |
| LISTA | bnb, ethereum | docs.bsc.lista.org; `lista-dao/lista-token` |
| WIN | tron | `wink-link/winklink-doc` |
| USELESS | solana | letsbonk.fun's launch record; theuselesscoin.com |
| BABYDOGE | bnb, ethereum, solana, base, ton | babydoge.com |
| TURBO | ethereum, solana, robinhood-chain | turbotoken.io |

### What was left out

- **Enjin Coin.** Its ERC-20 (`0xf629cbd9…`) is the form Enjin moved one-way
  to Enjin Blockchain in September 2023: holders burn it to claim native ENJ.
  A token replaced by a one-way migration is not kept beside its successor,
  and Enjin Blockchain is not a supported network.
- **Copies minted by a bridge that failed or is being closed.** ATH on Solana
  was minted through Aethir's LayerZero bridge, deprecated after its alt-chain
  contracts were exploited in April 2026, and is no longer backed (the bridge
  holds 27 ATH against 18.44 billion on Solana); SUSHI on BNB Smart Chain and
  Kava (Multichain anySUSHI, which Sushi calls insolvent) and on Celo (Optics,
  being sunset); WIN's BitTorrent Chain copies.
- **Third-party copies no issuer or bridge list names.** USELESS on BNB Smart
  Chain and TURBO on BNB Smart Chain, Chainlink CCIP tokens administered by a
  third party; Binance-Peg SUSHI and WIN; KNTQ's CCIP copies on Ethereum and
  BNB Smart Chain, which hold nothing and Kinetiq does not name; a Base "ATH"
  Aethir calls fake; SUSHI and YFI on NEAR, which the Rainbow Bridge's list
  names only on Ethereum and Aurora.
- **Deployments with under $1,000 in circulation**, 21 of them, among them
  AXL on Mantle, Celo, Kava EVM, Linea and Scroll, YFI on Optimism, Unichain,
  Avalanche and Katana, ZRX on Arbitrum, Unichain and Avalanche, VSN on BNB
  Smart Chain and HyperEVM, and RSR and TRAC on Unichain, where the Superchain
  list names them but nobody holds any.
- **Legacy contracts.** RSR's paused earlier contract (`0x8762…`), Golem's
  GNT and Maple's MPL.

### Findings worth retaining

- Canonical-bridge token lists name copies an issuer does not: 0x's own
  address registry gives no ZRX on Optimism, Base or Polygon, while the
  Superchain and Polygon lists name the standard bridges' ZRX there; CVX's
  Arbitrum and Polygon copies are named only by those networks' lists.
- FLUID on Polygon still reports the name `Instadapp (PoS)` and symbol `INST`
  from before the rename; the catalog's symbol is FLUID.
- BABYDOGE has 1 decimal on Solana and 9 elsewhere; FLUID and ZAMA have 9 on
  Solana against 18 on EVM networks.
- AIOZ's ERC-20 and BEP-20 are minted and burned by AIOZ's bridge against the
  native coin; AIOZ names them only in a 2021 post, and its current bridge
  docs describe the two forms without addresses.
- Arkham's site answers scripted reads and the built-in browser with a
  Cloudflare check, which was not attempted; ARKM rests on Arkham's own
  governance space, which names the token and its decimals.
- Nearly all ICNT is on Base, where it is backed by ICNT locked in the OP
  Stack bridge on Ethereum, so the two deployments' supplies count the same
  tokens.
- Kinetiq's token icon carries a grain overlay drawn with an embedded bitmap
  and `mix-blend-mode`, which CoreSVG ignores; the library's icon leaves it
  out.

No transaction was signed or broadcast during this audit.

## Thirty-three tokens added on 2026-11-30

Checked: 2026-11-30.

On 2026-11-30, 352 of CoinGecko's 500 largest coins by market capitalisation
were not in `core/data/tokens.toml`. Thirty-four of them are freely
transferable, worth $150 million or more each and deployed on networks the
catalog holds tokens on: exchange and project tokens such as WBT, HTX, VVV,
LIT and GT, two memecoins, and eight US dollar or euro stablecoins. Thirty-three
are added, with 73 deployments; Pearl is not, because no Pearl source names a
token on a supported network.

**Each added deployment is named, at its exact identifier, by its issuer or
by the official list of the bridge that mints it, and is a live token on its
network with the decimals the catalog gives it, read at a fixed block. 24 of
the 33 tokens draw their issuer's own mark; the other nine draw the letter
mark.**

### Evidence

- [Identity sources](sources.json): for each added deployment, the issuer's
  or bridge operator's list, a verbatim excerpt naming the identifier, and
  who mints it. 39 of the 143 source entries are GitHub files pinned to a
  commit; the rest are live pages read on the date above, GT's in a browser
  because gate.com refuses curl.
- [Chain reads](reads.json): for 78 deployments, the 73 added and five read
  and left out, the chain ID, bytecode, decimals, name, symbol and supply from
  a built-in endpoint of each network, with a rough value from supply and
  price.
- [Left out](excluded.json): 56 candidate deployments and why each was not
  added.
- [Icon sources](../icons/icons.json): where each of the 24 new icons comes from, its
  terms, the source's SHA-256 and the layout onto the library's disc; and why
  the other nine tokens have none.

### Additions

| Token | Networks | Sources |
| --- | --- | --- |
| WBT | ethereum, tron | Whitechain docs; `whitechain-labs` bridge config |
| BTW | bnb, ethereum | docs.bitway.com; bitway.com |
| RAIN | arbitrum | Rain Foundation's MiCA white paper |
| HTX | tron | htxdao.com |
| VVV | base | docs.venice.ai; `veniceai/api-docs` |
| PIEVERSE | ethereum, bnb | `Pieverse-Eng` repositories |
| GT | ethereum | Gate's cross-chain announcement (article 49375) |
| NIGHT | cardano | midnight.network/night; `midnightntwrk/midnight-node`; Cardano token registry |
| LIT | ethereum | Lighter's asset API; `elliottech/lighter-ts` |
| 币安人生 | bnb | four.meme launch page (archived 2025-10-06) |
| DRV | ethereum, arbitrum, base, optimism | derive.xyz/drv; `derivexyz/drv-oft-config` |
| APEPE | polygon | apepe.lol; Ape and Pepe docs |
| FF | ethereum, bnb | docs.falcon.finance; `falconfinance/docs`; Chainlink CCIP directory |
| KITE | ethereum, bnb, avalanche | Kite's smart-contracts list |
| UB | ethereum, bnb | `unibaseio/ub-contract` |
| GRASS | solana | grassfoundation.io; Grass docs |
| NFT (AINFT) | tron | foundation.ainft.com; `apenft/tokens` |
| BP | solana | Backpack Learn |
| SENT | ethereum | Polygon Agglayer rollup registry; Sentient's tokenomics and MiCA white paper |
| BEAM | ethereum, bnb, avalanche, base | `BuildOnBeam/beam-docs` |
| ZBCN | solana | Zebec's MiCA white paper; zebec.io |
| SOON | solana, bnb, base, hyperliquid | bridge.soo.network and staking.soo.network |
| GEOD | solana, polygon | docs.geodnet.com; `geodnet/GIP` |
| GOMINING | ethereum, bnb, solana, ton | docs.gomining.com; gomining.com/token |
| JASMY | ethereum | Jasmy white paper (archived) |
| U | bnb, ethereum, robinhood-chain, tron | u.tech multichain page |
| USDGO | solana, ethereum | usdgo.com addresses and transparency pages |
| SOFID | ethereum, solana | sofi.com/crypto/sofiusd |
| EURCV | ethereum, solana, xrp | SG-FORGE's product page and white paper |
| AUSD | ethereum, arbitrum, avalanche, base, katana, mantle, monad, polygon, solana | Agora's contract deployments |
| USDF | ethereum, bnb, xdc, base | docs.falcon.finance; Chainlink CCIP directory |
| USD0 | ethereum | Usual's USD0 fact sheet |
| OUSD | ethereum, base, solana | Open Standard's integration page and launch post |

### What was left out

- **Pearl.** Its only copy on a supported network is `prl.omft.near`, minted
  by the NEAR Intents PoA bridge, which neither Pearl nor NEAR runs; Pearl
  names no token address.
- **Copies minted by a bridge that has closed or been drained.** HTX on
  Ethereum and BNB Smart Chain and AINFT's two copies there are minted by the
  BitTorrent Chain bridge, which closed in June 2026; NIGHT on BNB Smart Chain
  is Wanchain's wrapper, whose Cardano-side backing was drained on
  2026-07-21.
- **A deployment whose transfers need the issuer's approval.** EURCV on
  Stellar (`EURCV:GCEYGIVO…`) has `auth_required` set: a holder receives it
  only on a trust line the issuer authorises.
- **Bridge copies no list names.** LIT on Robinhood Chain (`0xeeca2e7d…`) is
  the canonical bridge's token for Ethereum LIT: Robinhood's L1 Gateway Router
  returns it from `calculateL2TokenAddress`, and it holds about $1.5 million.
  Neither Lighter nor Robinhood names the address, and a bridge mapping read
  on chain is not a list, as the
  [2026-11-30 source check](#token-contract-sources-2026-11-30) decided for
  ZK on Ethereum and DAI on zkSync Era. DRV and KITE on HyperEVM, RAIN off
  Arbitrum and AUSD on Sui and BNB Smart Chain (dropped from Agora's list in
  2026) are left out for want of a current issuer source.
- **Deployments with under $1,000 in circulation**, 6 of them: USD0 on
  Arbitrum, Base and BNB Smart Chain, UB on Base, SOON on Ethereum and USDf
  on Solana, which has no supply yet.
- **A superseded contract.** KITE's second Ethereum contract (`0x90456725…`),
  named only in Kite's deprecated docs.

### Findings worth retaining

- U on Tron has 18 decimals, as on its EVM networks; CoinGecko gives 17.
- GoMining's Ethereum and BNB Smart Chain contracts still report the symbol
  `GMT`; the catalog's symbol is GOMINING.
- Gate burns GT by sending it to a burn address, so the Ethereum contract
  reports 300,000,000 while about 108 million are outstanding.
- OUSD on Base is one of Base's built-in B20 tokens: its account code is the
  single byte `0xef`, and ERC-20 reads answer as from a deployed contract.
- USDGO, SoFiUSD and AUSD on Solana are Token-2022 mints with a transfer-fee
  extension set to 0 basis points, which their issuers can raise, and a
  permanent delegate that can move or burn any holder's tokens.
- Falcon's USDf has 18 decimals on EVM networks and 9 on Solana.
- United Stables' white paper describes a confidential-balance feature; today
  `balanceOf` returns real balances on every network.
- GEOD's GIP-7, passed, moves GEOD from Polygon to Solana and ends Polygon
  support in March 2027.
- Pieverse's 1,000,000,000 cap is enforced by a per-network counter its
  owner can reset.
- 币安人生 has no issuer. The four.meme launchpad, whose factory created the
  contract, is the only first-party record of it, as pump.fun's would be for
  a Solana memecoin.

No transaction was signed or broadcast during this audit.

## Token contract sources, 2026-11-30

Checked: 2026-11-30.

Every contract deployment in `core/data/tokens.toml` (532) and
`core/data/testnet-tokens.toml` (23) at Beta Commit 281 was checked against
its issuer's list or the official list of the bridge that mints it. Earlier
records source 346 of them; none sourced the other 209.

**No catalog identifier contradicts its issuer: wherever an issuer or official
bridge list names the token on the deployment's network, it names the
catalog's identifier. 208 of the 209 unsourced deployments, all 23 test
deployments among them, are now named by their issuer or the bridge that
mints them. 336 of the 346 earlier-sourced ones are still named by a recorded
source, and 8 of the other 10 by a new one. Three deployments have no page
that names them, and all three are removed from the catalog: CRV on Ink,
whose address the Superchain list names for Unichain, and ZK on Ethereum and
DAI on zkSync Era, which rest on bridge registrations read on chain.**

### Evidence

- [Sources](sources.json): for each of the 216 deployments now sourced, the
  issuer's or bridge operator's list and an excerpt naming the identifier on
  its network (`decision_policy` says how markup is reduced); under
  `no_issuer_source`, the three without one, the pages tried, why each falls
  short and the catalog decision. 55 of the 239 source entries are GitHub
  files pinned to a commit or a versioned npm package; the rest are live
  pages read on the date above, seventeen deployments' in a browser because
  the page renders its addresses in script or refuses curl.
- [Earlier sources re-read](sources.json): every source URL an earlier
  record gives for the 346 earlier-sourced deployments, fetched again and
  searched for the identifier.

This record reads no chain except CRV's bridge token on Ink and Unichain
(`REMOTE_TOKEN()`, `BRIDGE()`, `totalSupply()`, in `sources.json`). The
[2026-11-24 record](#token-catalog-audit-and-multi-network-additions-2026-11-24) read the mainnet
deployments then in the catalog.

### Deployments now sourced

| Source | Deployments |
| --- | --- |
| Circle's USDC and EURC address tables | USDC on 21 mainnets and 17 test networks, EURC on 6 |
| Ethena's key addresses | ENA on 8 networks, USDe on 14, sUSDe on 12 |
| USDT0's deployments API | USDT0 on 10 networks, XAUt0 on 9 |
| Paxos's PYUSD and USDG pages | PYUSD on 3 mainnets and 5 test networks, USDG on 2 |
| `aave-dao/aave-address-book` | AAVE on 5 networks, GHO on 4 |
| `pancakeswap/pancake-developer` | CAKE on 8 networks |
| `curvefi/docs` | CRV on 8 networks |
| tether.to | USDT on 7 networks, XAUt on Ethereum |
| First Digital Labs's FDUSD page | FDUSD on 6 networks |
| World Liberty's contract addresses | USD1 on 5 networks, WLFI on Solana |
| Chainlink's LINK token contracts | LINK on 5 networks |
| `sky-ecosystem/spells-mainnet` (`src/test/addresses_*.sol`) | USDS on Arbitrum and Base, sUSDS on Arbitrum, Base and Optimism |
| Sky's chainlog | DAI, USDS and sUSDS on Ethereum |
| coinbase.com/cbbtc | cbBTC on 4 networks |
| Lombard's smart contracts page | LBTC on 4 networks |
| `lidofinance/docs` | LDO, stETH and wstETH on Ethereum, wstETH on Unichain |
| `pendle-finance/pendle-core-v2-public` | PENDLE on 4 networks |
| tusd.io | TUSD on 4 networks |
| Morpho's addresses | MORPHO on 3 networks |
| docs.usdd.io | USDD on Ethereum, TRON and BNB Smart Chain |
| BitTorrent's redenomination plan | BTT (TRC-20) and BTTOLD (TRC-10 `1002000`) |
| Uniswap's default token list | UNI on Ethereum and Unichain |
| usat.io | USAT on Ethereum and Celo |
| VeChain's built-in contracts | VTHO on VeChainThor and its test network |
| Wormhole's launch post; LayerZero metadata | USDS on Solana |
| Each project's own docs | ETH on Starknet (`starknet-io/starknet-addresses`), BUSD on Berachain, JUP, PYTH, RAY and PUMP on Solana, RLUSD on Ethereum, WLD on World Chain |

### Earlier sources that no longer name the deployment

- **ARB on Ethereum and Arbitrum.** `ArbitrumFoundation/docs` `main` no longer
  has `deployment-addresses.md`; docs.arbitrum.foundation serves the page.
- **GNO on Arbitrum.** `arb_whitelist_era.json` answers 403; Arbitrum's
  bridged whitelist (`arbed_arb_whitelist_era.json`) still lists it.
- **AXS on BNB Smart Chain, LEO on Ethereum, wBETH on Ethereum and BNB Smart
  Chain.** Ronin's, Bitfinex's and Binance's pages refuse curl or render the
  address in script; in a browser each still names it (Bitfinex as a link,
  Binance behind a copy button).
- **NOT on TON.** The white paper is a compressed PDF; its text names
  `EQAvlWFD…__NOT`, the friendly form of the catalog's `0:2f956143…`.

### Without an issuer source

All three are removed from the catalog.

- **CRV on Ink** (`0xac73671a…`). Curve's supported-chains table does not list
  Ink, and the Superchain list names this address for Unichain. On Ink it is
  the OP Stack standard bridge's token for Ethereum CRV, created by the
  factory at the address it also has on Unichain, and 1 CRV is in
  circulation, under the $1,000 below which the 2026-11-24 audit left a
  deployment out.
- **ZK on Ethereum and DAI on zkSync Era.** No ZKsync, ZK Nation or Sky page
  names either. The [2026-10-04 record](#reverification-of-59-preserved-token-deployments)
  identifies them by the L1 NativeTokenVault's registration and the shared
  bridge's `l2TokenAddress`, which shows a bridge mapping, not that the
  issuer lists the token.

### Findings worth retaining

- Ethena gives one address per token for "Most L2s" and lists the networks
  it covers; Solana, TON, Tempo, Aptos, ZKSync and Zircuit have rows of their
  own.
- USDT0 reuses addresses across its products: XAUt0 on Celo is at USDT0's
  Conflux eSpace address, and XAUt0 on Stable at USDT0's Plasma, HyperEVM and
  MegaETH address. The API is read per product and network.
- wbtc.network also lists a native WBTC on BNB Smart Chain
  (`0x39665e85…`) with nothing minted; the catalog lists the LayerZero WBTC
  (`0x0555e30d…`), which wbtc.network names too.
- Sky names its L2 USDS and sUSDS only in its spells repository's address
  files; Spark's docs list the same addresses.
- World Liberty writes USD1's Aptos address with a leading zero
  (`0x05fabd…`), as Cetus and SPX6900 do on Sui; the catalog holds core's
  canonical form without it.
- Pump.fun's PUMP page links its mint rather than printing it.
- firstdigitallabs.com answers curl and the built-in browser with
  Cloudflare's bot check, which was not attempted; its FDUSD page was read in
  the user's own Safari. It gives Sui's package address, without the coin
  type, and renders Arbitrum's address with "×" for "x". fdusd.io is a parked
  page.

No transaction was signed or broadcast during this audit.

## AERO replaced by the Aero token, 2026-11-27

Checked: 2026-11-27.

Aerodrome and Velodrome merged into Aero on 2026-10-21 (2026-10-22 00:00 UTC).
Holders upgrade one way through a portal: 1 legacy AERO to 1 new AERO, 1 VELO
to 0.044 AERO. Legacy AERO and VELO emissions ended at launch. The catalog
listed the legacy Aerodrome AERO on Base; it now lists the new AERO instead.

**The new AERO is named, at the exact address, by Aero's docs security page,
and is a live contract on Base with 18 decimals, name "Aero" and symbol
"AERO". Aero states AERO exists only on Base. CoinGecko lists it as `aero`
with the same Base contract; CoinPaprika has no listing for it.**

### Evidence

- [Identity sources](sources.json): Aero's security page, its AERO and sAERO
  page and the upgrade hub, with verbatim excerpts, and CoinGecko's listings
  of the new and legacy tokens. Live pages, read on the date above.
- [Chain reads](reads.json): chain ID, bytecode, decimals, name, symbol,
  supply and the EIP-1967 implementation slot of the new AERO, the legacy
  AERO and each xAERO, at one block per network from a built-in endpoint.
- [Icon source](../icons/icons.json): the brand-kit token mark, its SHA-256, the
  layout onto the library's disc and the CoreSVG comparison.

### Catalog change

| | Token | Network | Contract | Decimals |
| --- | --- | --- | --- | --- |
| added | `aero`, AERO, "Aero" | base | `0x3f5bf3edac59d650d8fdf9657a71f2f904a3a4ee` | 18 |
| removed | `aerodrome-finance`, AERO, "Aerodrome Finance" | base | `0x940181a94a35a4569e4529a3cdfb74e38fd98631` | 18 |

- The new token is not behind an EIP-1967 proxy. Its supply at Base block
  `0x3c3bb9c` is 2,154,914,347.6 AERO.
- The legacy token's supply is 2,008,752,775.3, the same as the 2026-11-24
  read: no emissions since launch. It still trades, and a holder can add it
  as a custom token and upgrade it on aerodrome.finance at any time.
- The artwork is Aero's token mark, a pinwheel on a light disc
  (`icons/crypto/aero.svg`); the legacy Aerodrome mark is removed.

### What was left out

- **xAERO** on Optimism, Arbitrum, Ethereum, Ink, Robinhood Chain and Arc. It
  is the receipt token Aero pays rewards in off Base: symbol `xAERO` on chain,
  redeemable 1:1 for AERO on Base and movable only back to Base. Each holds
  between 16,341 and 262,680 xAERO. Aero's security page also lists a Base
  xAERO, which holds dust.
- **The legacy AERO beside the new one.** It is replaced by a one-way
  upgrade, as RNDR was by RENDER in the 2026-11-24 audit.

No transaction was signed or broadcast during this audit.

## Token catalog audit and multi-network additions, 2026-11-24

Checked: 2026-11-24.

Every contract deployment in `core/data/tokens.toml` at Beta Commit 258 was
read on its network and compared with CoinGecko's and CoinPaprika's listings.
Deployments that disagreed or had no kept source were traced to their issuer or
bridge. 252 deployments were then added: 122 of 44 new tokens, and 130 that
put catalog tokens on more networks.

**All 278 readable existing deployments are live contracts on the right network
with the catalog's decimals, and every disagreement with CoinGecko resolves in
the catalog's favour. Three CoinPaprika ids were wrong and are fixed. Each added
deployment is named, at its exact identifier, by its issuer or by the official
list of the bridge that mints it, and was read on chain at a fixed block.**

### Evidence

- [Existing deployments read on chain](reads.json): 283 rows, every
  contract deployment except the two Asset Hub assets, which
  [notes.md](#eight-stablecoin-deployments-added-on-2026-11-24) read.
- [CoinGecko and CoinPaprika cross-checks](evidence.json): the 40
  deployments whose contract CoinGecko does not list under the same coin, each
  with its resolution, and the CoinPaprika ids that did not match.
- [Identity sources](sources.json): for each added deployment and each
  existing one whose source this record supplies, the issuer's or bridge
  operator's list, a verbatim excerpt and who mints it. 199 source entries are
  GitHub files pinned to a commit; the rest are live pages read on the date
  above.
- [Added deployments read on chain](reads.json): chain ID, bytecode,
  decimals, name, symbol and supply, with a rough value from supply and price.
- [Left out](excluded.json): 155 candidate deployments and why each was not
  added.
- [Icon sources](../icons/icons.json): where each of the 37 new icons comes from, its
  terms and the source file's SHA-256. BONK, WIF, PENGU, TRUMP and DOGS publish
  no first-party vector mark (TRUMP only a wordmark), and Aster's and Orca's
  brand terms forbid altering theirs, so these seven name no artwork and the
  apps draw their letter badge.

### Existing deployments

- **278 of 283 read correctly**: chain ID, bytecode (or mint, jetton master,
  coin metadata, account) and decimals all match.
- **The five Blast deployments were not read.** Both built-in Blast endpoints
  refuse this client (`blast-rpc.publicnode.com` 403,
  `rpc.blast.io` closes the TLS connection), as did the public alternatives
  tried. Their contracts are unchanged.
- **Sui was read through `graphql.mainnet.sui.io`.** Every built-in Sui
  endpoint answers JSON-RPC with "deprecated, use gRPC or GraphQL"; Sui
  retired JSON-RPC on public fullnodes.
- **ENA on TON is right.** CoinGecko lists `EQAPh9RC…`, which is Ethena's
  LayerZero contract on TON, not a jetton; Ethena's key addresses name the
  catalog's `EQAFhZFZ…` (`0:0585…`).
- **LINK on BNB Chain is right.** Chainlink names `0x404460c6…`; CoinGecko's
  `0xf8a0bf9c…` is Binance-Peg LINK, which Chainlink says is not ERC-677 and
  converts through PegSwap.
- **USDC on Linea is Circle's own now**; Circle's table lists the address.
  USDC on Scroll and Mantle is bridged USDC.e from each network's bridge.
- DAI on Arbitrum, Optimism and Scroll, which no earlier record sourced, is
  named by each network's canonical token list.
- **CoinPaprika:** Gram's `ton-tontoken` was an unrelated Ethereum token
  (now `toncoin-the-open-network`); `dym-dymension` does not exist (now
  `dym-dymension-iou`, CoinPaprika's only active Dymension); USD Blast's
  `usdb-usdb` is inactive (now empty).

### Additions

| Token | | Networks | Sources |
| --- | --- | --- | --- |
| 1INCH | new | ethereum, bnb, base, avalanche, polygon | 1inch.com; Polygon, Avalanche Bridge and Superchain token lists |
| APE | new | ethereum, arbitrum, bnb, polygon, solana, hyperliquid, robinhood-chain | ApeChain docs; LayerZero OFT metadata; Polygon token list |
| AXS | new | ethereum, bnb, polygon | Ronin support; Polygon token list |
| BAT | new | ethereum, solana, polygon, avalanche | basicattentiontoken.org; Brave support; Polygon and Avalanche Bridge lists |
| CBETH | new | ethereum, base, arbitrum, optimism, polygon | coinbase.com; Superchain, Arbitrum and Polygon token lists |
| CETUS | new | sui | Cetus docs and SDK |
| COMP | new | ethereum, base, arbitrum, polygon, optimism, mantle, avalanche | compound-finance/comet; Polygon, Avalanche Bridge and Superchain lists |
| CRVUSD | new | ethereum, arbitrum, optimism, base, polygon, sonic, zksync-era | curvefi/docs; Superchain and Polygon lists |
| DEEP | new | sui | MystenLabs/sui-docs |
| EIGEN | new | ethereum, arbitrum | Layr-Labs/eigenlayer-contracts; Arbitrum token list |
| FET | new | ethereum, polygon | fetchai bridge repository; Polygon token list |
| FLOKI | new | ethereum, bnb | floki.com |
| GALA | new | ethereum | news.gala.com |
| GMX | new | arbitrum, avalanche, solana | docs.gmx.io |
| GNO | new | ethereum, arbitrum, polygon | gnosischain/documentation; Arbitrum and Polygon lists |
| GRT | new | ethereum, arbitrum, polygon | graphprotocol/docs; Arbitrum and Polygon lists |
| HNT | new | solana | helium/docs |
| IMX | new | ethereum | immutable/zkevm-bridge-contracts |
| JST | new | tron | docs.justlend.org; justlend-interface |
| JTO | new | solana | jito-foundation/jito-omnidocs and distributor |
| MANA | new | ethereum, polygon | decentraland-transactions; Polygon list |
| NEXO | new | ethereum, polygon, arbitrum | nexo.com; NEXO-Token; Arbitrum and Polygon lists |
| NOT | new | ton | Notcoin's MiCA white paper |
| QNT | new | ethereum, arbitrum, polygon | quantnetwork's treasury repository; Arbitrum and Polygon lists |
| RENDER | new | solana | know.rendernetwork.com |
| SAFE | new | ethereum | safefoundation.org; safe-token |
| SAND | new | ethereum, polygon, base, bnb | sandbox-smart-contracts; LayerZero OFT metadata |
| SNEK | new | cardano | snek.com (archived); Cardano token registry |
| SNX | new | ethereum, optimism, polygon | docs.synthetix.io; Superchain and Polygon lists |
| SPX | new | ethereum, base, solana, sui | spx6900.com; Superchain list |
| SUN | new | tron | docs.sun.io; docs.justlend.org |
| TWT | new | bnb | trustwallet.com; trustwallet/assets |
| VIRTUAL | new | base, ethereum, solana, robinhood-chain, arc | whitepaper.virtuals.io; Chainlink CCIP directory |
| W | new | solana, ethereum, arbitrum, optimism, base | wormhole-foundation/connect-w and wormhole-dashboard |
| WAL | new | sui | MystenLabs/walrus |
| WBETH | new | ethereum, bnb | binance.com |
| WEETH | new | ethereum, arbitrum, base, optimism, bnb, linea, avalanche, hyperliquid, ink, katana, monad, plasma, stable, unichain | ether.fi docs; LayerZero OFT metadata; Arbitrum list |
| BONK | new, no icon | solana | bonkcoin.com (archived) |
| DOGS | new, no icon | ton | dogs.dev |
| PENGU | new, no icon | ethereum, solana, bnb | pudgypenguins.com (archived); LayerZero OFT metadata |
| TRUMP | new, no icon | solana, tron | gettrumpmemes.com |
| WIF | new, no icon | solana | dogwifcoin.org (archived) |
| ASTER | new, no icon | bnb | docs.asterdex.com |
| ORCA | new, no icon | solana | docs.orca.so |
| AAVE | networks | avalanche, starknet | Avalanche Bridge; aave-address-book; StarkGate |
| CAKE | networks | aptos | pancake-developer |
| CHZ, INJ, METIS, OKB, STRK | networks | ethereum | each project's own docs or repository |
| ENA | networks | avalanche, hyperliquid | LayerZero OFT metadata (run by Ethena) |
| EURC | networks | stellar, world-chain | Circle |
| GHO | networks | ink, plasma, monad, mantle | aave-address-book |
| LBTC | networks | sui, avalanche, monad | docs.lombard.finance; lombard-finance repositories |
| LINK | networks | base, optimism, polygon, scroll, zksync-era, celo, metis, robinhood-chain, 0g | Chainlink documentation |
| MORPHO | networks | katana | docs.morpho.org |
| PAXG | networks | base, solana | docs.paxos.com |
| PENDLE | networks | optimism, sonic, berachain, hyperliquid, monad, robinhood-chain, x-layer, mantle, plasma | pendle-core-v2-public; LayerZero metadata; Superchain and Mantle lists |
| PYUSD | networks | stellar, polygon, x-layer, stable | docs.paxos.com; Paxos's stellar.toml |
| RETH | networks | unichain, polygon, zksync-era, scroll, starknet | docs.rocketpool.net; network token lists |
| RLUSD | networks | xrp, base | docs.ripple.com |
| SUSDE | networks | avalanche, monad, plasma, hyperliquid, bnb | docs.ethena.fi; LayerZero metadata |
| UNI | networks | arbitrum, optimism, polygon, base, bnb, avalanche, celo, linea, scroll, starknet | Uniswap default list; network token lists |
| USAT | networks | avalanche | usat.io; LayerZero metadata |
| USD1 | networks | mantle, monad | docs.worldlibertyfinancial.com |
| USDC | networks | stellar, xrp, starknet | Circle; Circle's stellar.toml |
| USDE | networks | avalanche, manta-pacific, monad, plasma, hyperliquid, robinhood-chain, ink | docs.ethena.fi; LayerZero metadata |
| USDG | networks | ink, x-layer, mantle, arbitrum | docs.paxos.com |
| USDT0 | networks | monad | docs.usdt0.to |
| WBTC | networks | sei, monad, avalanche, sonic, berachain, bnb, unichain, optimism, arbitrum, polygon, linea, scroll, solana, tron, kava-evm, 0g, mantle, celo | wbtc.network; network token lists |
| WETH | networks | arbitrum, optimism, base, unichain, ink, world-chain, polygon, linea, scroll, zksync-era, mantle, avalanche, celo | OP Stack predeploys; network token lists |
| WSTETH | networks | arbitrum, optimism, base, polygon, linea, scroll, zksync-era, mantle, bnb, starknet | docs.lido.fi; StarkGate |
| XAUT0 | networks | monad, plasma | docs.usdt0.to |
| ZRO | networks | polygon, optimism, avalanche | LayerZero OFT metadata |

### What was left out

- **A different copy where the issuer names one.** WBTC.e on Avalanche, the
  OP-bridge WBTC on Unichain and StarkGate's on Starknet (wbtc.network names
  the LayerZero WBTC), the canonical-bridge LINK on Celo, Unichain, Linea and
  Polygon (Chainlink names another), and Binance-Peg LINK on BNB Chain.
- **Third-party copies the issuer does not list.** EURC on Optimism (ether.fi's
  LayerZero copy), PYUSD0 on Ink, CCIP and LayerZero copies of wstETH, rETH and
  cbBTC on newer networks, BONK's Wormhole wrappers, WIF's LayerZero copies,
  and FLOKI, GALA and SNX copies their issuers disown or no longer support.
- **Deprecated deployments.** LBTC on Katana, Berachain, Sonic and Starknet;
  weETH on Scroll, zkSync Era, Blast, Berachain and Sonic; the pre-2021 AXS,
  GALA v1, RNDR on Ethereum (upgraded one-way to RENDER on Solana) and SUNOLD,
  whose contract also reports the symbol SUN.
- **tsUSDe on TON**, which Ethena lists in its sUSDe column but is a different
  token.
- **Deployments with under $1,000 in circulation**, 78 of them: issuer-listed
  but held by almost no one (LINK on seven networks has none in circulation).
- **Fartcoin and Kamino**, for which no issuer source names the mint
  (Fartcoin has no issuer at all).

### Findings worth retaining

- BONK, WIF, PENGU and SNEK rest on archived copies of the issuer's own page:
  each live site blocks automated reads or renders its addresses in script.
- Precision differs by deployment: USD1 has 6 decimals on Monad and 18 on
  Mantle; W has 6 on Solana and 18 on EVM networks; Solana APE and GMX have 9,
  Solana BAT 8, against 18 on EVM.
- The SAND address on Base and BNB Chain is The Sandbox's LayerZero token; on
  Ethereum the same address is the adapter, not a token.
- XRP Ledger RLUSD and USDC are 40-hex currency codes. Stellar PYUSD's issuer
  has clawback enabled. Paxos lists only the Soroban wrapper for Stellar PYUSD;
  its stellar.toml names the classic asset.
- FLOKI charges 0.3% on DEX buys and sells.
- ORCA's mint authority is still set, though Orca's docs call its supply fixed
  at 75,000,000.
- Many contracts report a bridge suffix (`DAI.e`, `LINK.e`, `UNI.e`, `fxcbETH`)
  or a different case (`wBETH`, `Cake`, `Metis`); the catalog's symbol is the
  token's.

No transaction was signed or broadcast during this audit.

## Eight stablecoin deployments added on 2026-11-24

Checked: 2026-11-24.

USDT and USDC on BNB Smart Chain, USDT0 on Plasma, USDC on Sei, USDT on Celo,
USDT on opBNB, and USDT and USDC on Polkadot Asset Hub were added to
`core/data/tokens.toml`. Exchanges list deposits and withdrawals on each of
these networks; the catalog had none of them.

**All eight are named, at the exact address or asset ID, by their issuer or by
the operator of the bridge that mints them. The six EVM deployments pass a
read-only chain-ID, bytecode and decimals check at a fixed block; the two
Asset Hub assets are live, sufficient and state six decimals on each built-in
Asset Hub node.**

### Evidence

- [Identity sources](sources.json): for each deployment, the issuer's or the
  bridge operator's list, an excerpt, and who mints it. GitHub sources are
  pinned to a commit; the Binance, Tether, Circle and USDT0 pages are live and
  were read on 2026-11-24.
- [Fixed-block chain reads](reads.json): chain ID, bytecode size and
  hash, `decimals()`, `name()` and `symbol()` from a built-in endpoint of each
  network, and for opBNB the bridge mapping (`REMOTE_TOKEN()`, `BRIDGE()`).
- [Asset Hub reads](reads.json): assets 1984 and 1337's `Asset` and
  `Metadata` entries at the finalized head of each built-in Polkadot and
  Westend Asset Hub node, decoded by that node's runtime metadata. They also
  show each node serves the `Assets` storage its new `token-balance`
  capability claims.

### Deployments

| Asset | Network | Contract | Decimals | Minted by | Primary source |
| --- | --- | --- | --- | --- | --- |
| USDT | bnb | `0x55d398326f99059ff775485246999027b3197955` | 18 | Binance (Binance-Peg) | [Binance proof of collateral](https://www.binance.com/en/proof-of-collateral), [BNB Chain](https://raw.githubusercontent.com/bnb-chain/bcfusion/26b36d15803eb30edfa1db08290c0fd8d247c42c/README.md) |
| USDC | bnb | `0x8ac76a51cc950d9822d68b83fe1ad97b32cd580d` | 18 | Binance (Binance-Peg) | [Binance proof of collateral](https://www.binance.com/en/proof-of-collateral), [BNB Chain](https://raw.githubusercontent.com/bnb-chain/bcfusion/26b36d15803eb30edfa1db08290c0fd8d247c42c/README.md) |
| USDT0 | plasma | `0xb8ce59fc3717ada4c02eadf9682a9e934f625ebb` | 6 | USDT0 | [USDT0 deployments](https://docs.usdt0.to/api/deployments) |
| USDC | sei | `0xe15fc38f6d8c56af07bbcbe3baf5708a2bf42392` | 6 | Circle | [Circle](https://developers.circle.com/stablecoins/usdc-contract-addresses) |
| USDT | celo | `0x48065fbbe25f71c9282ddf5e1cd6d6a887483d5e` | 6 | Tether | [Tether](https://tether.to/en/supported-protocols/), [Celo docs](https://raw.githubusercontent.com/celo-org/docs/dc39161794c0d764571a85d4d0daa8b36c9ee4a1/build/tools/contracts/stablecoin-contracts.mdx) |
| USDT | opbnb | `0x9e5aac1ba1a2e6aed6b32689dfcf62a509ca96f3` | 18 | opBNB standard bridge, from the BNB Smart Chain USDT | [opBNB bridge tokens](https://raw.githubusercontent.com/bnb-chain/opbnb-bridge-tokens/21699c666d8a337b54d8e181b4fb6088f4172f9d/data/USDT/data.json) |
| USDT | polkadot | asset `1984` | 6 | Tether | [Tether](https://tether.to/en/supported-protocols/) |
| USDC | polkadot | asset `1337` | 6 | Circle | [Circle](https://developers.circle.com/stablecoins/usdc-contract-addresses) |

### Findings worth retaining

- The BNB Smart Chain USDT and USDC are Binance's wrapped tokens, not Tether's
  or Circle's: Tether lists only XAU₮ on BNB Smart Chain, and Circle lists no
  USDC there. Their contracts name themselves Tether USD and USD Coin, and
  Binance publishes the Ethereum holdings that back them. They are listed
  under `tether` and `usd-coin`, as bridge wrappers such as Avalanche's DAI.e
  are under the token they wrap. opBNB's USDT is a second wrap: the opBNB
  standard bridge's token for the BNB Smart Chain USDT.
- BNB Smart Chain and opBNB tokens have 18 decimals, not the 6 of the
  issuers' own deployments; precision belongs to the deployment.
- Celo's USDT contract calls itself `USD₮`. Paying Celo gas in USDT uses the
  fee-currency adapter `0x0e2a3e05bc9a16f5292a6170456a710cb89c6f72`, which is
  not the token.
- USDT0 deploys its token at the same address on several networks; the Plasma
  entry quoted is the one with chain ID 9745 under `usdt0.native`.
- Asset Hub USDT and USDC have a minimum balance of 10,000 units (0.01): a
  holding left with less is removed. On Westend, 1984 is a test asset and 1337
  another asset entirely (six and three decimals); Circle's Westend USDC is
  31337. No Westend asset is added.

## Reverification of 59 preserved token deployments

Checked: 2026-10-04.

Checked on 2026-10-04. The earlier audit recorded missing retained issuer/bridge evidence; it did not establish that the original contracts were wrong. This follow-up examines every one of those deployments, including official announcements, issuer repositories, canonical bridge token lists and live bridge mappings.

**58 deployments are verified and active again. The unresolved Avalanche PEPE deployment was removed at the user's explicit request.** The reactivated records retain their original addresses, standards and decimals. The 21 previously commented token identities and 21 wiki descriptions are active again, including PEPE on Ethereum, Arbitrum and BNB.

Every original contract passed a read-only network-ID, nonempty-bytecode and ERC-20 decimals check at a fixed block. Metadata is supplemental evidence: a symbol or precision does not authenticate a token. GitHub sources are pinned to reviewed commits where available, and the evidence records distinguish issuer deployments from bridge wrappers.

### Evidence

- [Complete decisions for all 59 deployments](sources.json).
- [Issuer assets](sources.json), [DeFi and canonical bridges](sources.json), and [multichain assets](sources.json): exact original address, primary sources, excerpts, bridge version and precision evidence.
- [All 59 fixed-block metadata checks](reads.json).
- [Offline CLI catalog checks](evidence.json): 58 exact active matches and the excluded Avalanche deployment across 15 networks, recorded before its commented source entry was removed.
- [zkSync DAI bidirectional bridge mapping](evidence.json) and [Ethereum ZK official Vault registration](evidence.json).
- [Official LayerZero metadata excerpts](evidence.json) and [OFT registry excerpts](evidence.json).

### Removed deployment

PEPE on Avalanche at `0xa659d083b677d6bffe1cb704e1473b896727be6d` is an ERC-20 OFT v2 wrapper. [Reciprocal peers and the actual Ethereum adapter](evidence.json) connect it to Ethereum PEPE at `0x6982508145454ce325ddbe47a25d4ec3d2311933`. That proves the underlying asset relationship. It does not establish issuer or official bridge operator identity: the actual adapter is absent from the reviewed official LayerZero metadata and has a different owner from the registered PEPE bridges. [Operator readings](evidence.json) record this difference. The issuer-linked bridge page was unavailable, and no reviewed issuer, Avalanche bridge or official token-list source authenticated this exact deployment.

The user explicitly requested deletion after reviewing this unresolved provenance question. The commented TOML deployment and its open verification item have been removed. Its evidence remains here as research history; no alternate address is substituted. This is not a finding that the asset is counterfeit.

### Findings worth retaining

- Celo and Mantle CRV originals are listed by their official native bridge directories. Other addresses in Curve SDK belong to other deployments and do not justify replacing these records.
- Optimism ETHFI at `0xe0080d2f853ecddbd81a643dc10da075df26fd3f` is a token on that network. The same address on Ethereum is an adapter; official LayerZero metadata identifies the Optimism token and its issuer Ethereum origin independently.
- Ethereum ZK is registered by the documented official NativeTokenVault against issuer ZK on chain 324. The current factory calculation gives another address; the existing registered mapping establishes this deployment.
- Avalanche DAI is the official Avalanche Bridge DAI.e wrapper. WLD on Optimism remains the documented legacy bridge deployment. PEPE on Arbitrum/BNB is a registered third-party LayerZero OFT v1 bridge asset, without an assertion of issuer endorsement.

### Deployment source index

| Asset | Network | Result | Primary source |
| --- | --- | --- | --- |
| POL | ethereum | Active | [Source](https://polygon.technology/blog/polygon-2-0-milestone-pol-contracts-are-live-on-ethereum-mainnet) |
| MNT | ethereum | Active | [Source](https://raw.githubusercontent.com/mantlenetworkio/mantle/main/packages/sdk/src/utils/contracts.ts) |
| CRO | ethereum | Active | [Source](https://crypto.com/price/cronos) |
| AERO | base | Active | [Source](https://raw.githubusercontent.com/aerodrome-finance/contracts/main/README.md) |
| ARB | ethereum | Active | [Source](https://raw.githubusercontent.com/ArbitrumFoundation/docs/main/docs/deployment-addresses.md) |
| ARB | arbitrum | Active | [Source](https://raw.githubusercontent.com/ArbitrumFoundation/docs/main/docs/deployment-addresses.md) |
| BGB | ethereum | Active | [Source](https://www.bitget.com/asia/activity-hub/BGB/intro) |
| BLAST | blast | Active | [Source](https://assets.blast.io/cn/q2-2024.pdf) |
| CRV | celo | Active | [Source](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/d2065d3c28ea4a3006d147bd16508a9bb1e016ad/data/CRV/data.json) |
| CRV | mantle | Active | [Source](https://raw.githubusercontent.com/mantlenetworkio/mantle-token-lists/3e0c8212bf12d6848dc6bd01be60b920bb576a5e/data/CRV/data.json) |
| CRV | x-layer | Active | [Source](https://raw.githubusercontent.com/curvefi/curve-js/fdf70ea6af581790699a797e522360d27400c105/src/constants/coins/xlayer.ts) |
| DAI | base | Active | [Source](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/d2065d3c28ea4a3006d147bd16508a9bb1e016ad/data/DAI/data.json) |
| DAI | polygon | Active | [Source](https://raw.githubusercontent.com/maticnetwork/polygon-token-list/28c3afa156d3ffb95cd553b4c4ef6e48ee7e3756/src/tokens/defaultTokens.json) |
| DAI | avalanche | Active | [Source](https://raw.githubusercontent.com/ava-labs/avalanche-bridge-resources/97e5c9339712704c7bdbc2de6df40315db5c5c7c/avalanche_contract_address.json) |
| DAI | linea | Active | [Source](https://raw.githubusercontent.com/Consensys/linea-token-list/5b7fb76ba5e3db3ffc879f38ca8f0b82fa678ac9/json/linea-mainnet-token-shortlist.json) |
| DAI | zksync-era | Active | [Source](https://raw.githubusercontent.com/matter-labs/era-contracts/be9a1fec4938e81c4f5d21c127fe49e51bac863e/l1-contracts/contracts/bridge/L2SharedBridgeLegacy.sol) |
| DAI | unichain | Active | [Source](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/d2065d3c28ea4a3006d147bd16508a9bb1e016ad/data/DAI/data.json) |
| DAI | celo | Active | [Source](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/d2065d3c28ea4a3006d147bd16508a9bb1e016ad/data/DAI/data.json) |
| ENS | ethereum | Active | [Source](https://basics.ensdao.org/ens-token) |
| ETHFI | ethereum | Active | [Source](https://github.com/etherfi-protocol/ethfi-wormhole/blob/4e3ad2912f98f6f967b9043f2774aba19f714f8b/utils/constants.sol) |
| ETHFI | arbitrum | Active | [Source](https://github.com/etherfi-protocol/ethfi-wormhole/blob/4e3ad2912f98f6f967b9043f2774aba19f714f8b/utils/constants.sol) |
| ETHFI | base | Active | [Source](https://github.com/etherfi-protocol/ethfi-wormhole/blob/4e3ad2912f98f6f967b9043f2774aba19f714f8b/utils/constants.sol) |
| ETHFI | scroll | Active | [Source](https://github.com/etherfi-protocol/ethfi-wormhole/blob/4e3ad2912f98f6f967b9043f2774aba19f714f8b/utils/constants.sol) |
| ETHFI | optimism | Active | [Source](https://metadata.layerzero-api.com/v1/metadata) |
| KCS | ethereum | Active | [Source](https://www.kucoin.com/announcement/en-kucoin-token) |
| LDO | arbitrum | Active | [Source](https://tokenlist.arbitrum.io/ArbTokenLists/arbed_uniswap_labs_default.json) |
| LDO | optimism | Active | [Source](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/d2065d3c28ea4a3006d147bd16508a9bb1e016ad/data/LDO/data.json) |
| LDO | polygon | Active | [Source](https://raw.githubusercontent.com/maticnetwork/polygon-token-list/28c3afa156d3ffb95cd553b4c4ef6e48ee7e3756/src/tokens/defaultTokens.json) |
| LEO | ethereum | Active | [Source](https://support.bitfinex.com/hc/en-us/articles/360023617554-Unus-Sed-LEO-Token-Conversion) |
| LINEA | ethereum | Active | [Source](https://docs.linea.build/network/overview/tokenomics) |
| LINEA | linea | Active | [Source](https://docs.linea.build/network/overview/tokenomics) |
| ONDO | ethereum | Active | [Source](https://docs.ondo.foundation/ondo-token) |
| OP | optimism | Active | [Source](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/master/data/OP/data.json) |
| PAXG | ethereum | Active | [Source](https://raw.githubusercontent.com/paxosglobal/paxos-gold-contract/master/README.md) |
| PEPE | ethereum | Active | [Source](https://pepe.vip) |
| PEPE | arbitrum | Active | [Source](https://metadata.layerzero-api.com/v1/metadata/experiment/ofts/list?symbols=ZRO,ETHFI,PEPE) |
| PEPE | avalanche | Removed at user request | [Source](https://docs.layerzero.network/v2/concepts/technical-reference/oft-reference) |
| PEPE | bnb | Active | [Source](https://metadata.layerzero-api.com/v1/metadata/experiment/ofts/list?symbols=ZRO,ETHFI,PEPE) |
| RETH | ethereum | Active | [Source](https://raw.githubusercontent.com/rocket-pool/docs.rocketpool.net/f5ebf7e5b387bd3b10d8ecdeeb37dc6c387688b3/docs/en/protocol/contracts-integrations.md) |
| RETH | arbitrum | Active | [Source](https://raw.githubusercontent.com/rocket-pool/docs.rocketpool.net/f5ebf7e5b387bd3b10d8ecdeeb37dc6c387688b3/docs/en/protocol/contracts-integrations.md) |
| RETH | optimism | Active | [Source](https://raw.githubusercontent.com/rocket-pool/docs.rocketpool.net/f5ebf7e5b387bd3b10d8ecdeeb37dc6c387688b3/docs/en/protocol/contracts-integrations.md) |
| RETH | base | Active | [Source](https://raw.githubusercontent.com/rocket-pool/docs.rocketpool.net/f5ebf7e5b387bd3b10d8ecdeeb37dc6c387688b3/docs/en/protocol/contracts-integrations.md) |
| SCR | scroll | Active | [Source](https://gov.scroll.io/proposals/32195966105875256982966851806785706747970993241469507520936106720258197550754) |
| SHIB | ethereum | Active | [Source](https://shib.io/_next/static/chunks/77046-9bdd5a8a3361c361.js) |
| SKY | ethereum | Active | [Source](https://chainlog.sky.money/api/mainnet/active.json) |
| SUSDS | avalanche | Active | [Source](https://forum.skyeco.com/t/skylink-bridge-to-avalanche/27825) |
| USDS | avalanche | Active | [Source](https://forum.skyeco.com/t/skylink-bridge-to-avalanche/27825) |
| WBTC | ethereum | Active | [Source](https://docs.wbtc.network/resources/contract-addresses) |
| WETH | ethereum | Active | [Source](https://raw.githubusercontent.com/gnosis/canonical-weth/master/README.md) |
| WLD | ethereum | Active | [Source](https://whitepaper.world.org/designing-for-scale/2025-04-28) |
| WLD | optimism | Active | [Source](https://whitepaper.world.org/designing-for-scale/2025-04-28) |
| WLFI | ethereum | Active | [Source](https://docs.worldlibertyfinancial.com/wlfi-token/contract-addresses) |
| WLFI | bnb | Active | [Source](https://docs.worldlibertyfinancial.com/wlfi-token/contract-addresses) |
| ZK | ethereum | Active | [Source](https://docs.zksync.io/zksync-protocol/contracts/l1-contracts/zk-chain-addresses) |
| ZK | zksync-era | Active | [Source](https://docs.zknation.io/zk-token/zk-token) |
| ZRO | ethereum | Active | [Source](https://metadata.layerzero-api.com/v1/metadata/experiment/ofts/list?symbols=ZRO,ETHFI,PEPE) |
| ZRO | arbitrum | Active | [Source](https://metadata.layerzero-api.com/v1/metadata/experiment/ofts/list?symbols=ZRO,ETHFI,PEPE) |
| ZRO | base | Active | [Source](https://metadata.layerzero-api.com/v1/metadata/experiment/ofts/list?symbols=ZRO,ETHFI,PEPE) |
| ZRO | bnb | Active | [Source](https://metadata.layerzero-api.com/v1/metadata/experiment/ofts/list?symbols=ZRO,ETHFI,PEPE) |

### Offline verification

Catalog and wiki regression tests exercise identity uniqueness, canonical deployment IDs, protocol validation, exact original-data retention and wiki/catalog coverage. The catalog regression now follows each recorded decision, including explicit removal. The earlier CLI check reads every audited network in a throwaway data directory and matches each verified deployment by contract and precision. The removed Avalanche wrapper remains absent.

```sh
cargo test -p spectra_core tokens:: --lib
cargo test -p spectra_core wiki:: --lib
spectra --json token catalog --chain ethereum
spectra --json token catalog --chain avalanche
```

No transaction was signed or broadcast during this research.
