# Endpoints

Every built-in endpoint in `core/data/endpoints.toml` and its newest check,
read-only and without credentials. The newest check (2026-12-10) exercised
each capability every endpoint claims with the requests Spectra's adapter
makes; a broadcast route was sent a payload that decodes to no transaction.
Each endpoint's network was last asked through core on the date its row gives
beside it: 2026-11-26 for the full check, later for endpoints added since.
The lightwalletd servers' transaction lookups were checked on 2026-12-12.

| File | What it holds |
|---|---|
| [capabilities.json](capabilities.json) | Per endpoint, each claimed capability exercised and its answer (2026-12-10). |
| [identity.json](identity.json) | Per endpoint, the network it answered as, through core (2026-11-26). |
| [baseline-probe.json](baseline-probe.json) | The health probe as it was before the 2026-11-26 corrections. |
| [candidates.json](candidates.json) | Providers asked for networks with no built-in indexer, and their answers (2026-12-11); none is in the catalog. |
| [services.json](services.json) | Checks of particular services: Cosmos clients, EVM fee history, Litecoin MWEB, Cardano assets, issued assets, NFTs, Zcash shielded, Zcash transaction lookups, Monero, NearBlocks, toncenter. |
| [probe/](probe/) | The capability probe, which reads each network's facts from `core/src/registry/`. Run it again from the repository root with `python3 -B audits/endpoints/probe --out audits/endpoints/capabilities.json`. |
| [notes.md](notes.md) | What each check found. |

| Network | Endpoint | API | Result | Checked |
|---|---|---|---|---|
| Plasma | `rpc.plasma.to` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Monad | `rpc.monad.xyz` | evm-json-rpc | failed: broadcast (the undecodable payload: HTTP 503 "screening unavailable"); network verified (2026-11-26) | 2026-12-10 |
| Monad | `rpc1.monad.xyz` | evm-json-rpc | failed: broadcast (the undecodable payload: HTTP 503 "screening unavailable"); network verified (2026-11-26) | 2026-12-10 |
| World Chain | `worldchain-mainnet.g.alchemy.com/public` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| World Chain | `worldchain-mainnet.explorer.alchemy.com` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Kaia | `public-en.node.kaia.io` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| XDC Network | `rpc.xinfin.network` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| XDC Network | `erpc.xinfin.network` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Robinhood Chain | `rpc.mainnet.chain.robinhood.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Kava EVM | `evm.kava-rpc.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Kava EVM | `evm.kava.io` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Chiliz Chain | `rpc.chiliz.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Chiliz Chain | `chiliz-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Chiliz Chain | `scan-api.chiliz.com` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26); NFT inventory answers (notes.md 2026-12-03) | 2026-12-10 |
| Stable | `rpc.stable.xyz` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Arc | `rpc.mainnet.arc.io` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Arc | `rpc.drpc.mainnet.arc.io` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Manta Pacific | `pacific-rpc.manta.network/http` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Manta Pacific | `pacific-explorer.manta.network` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26); NFT inventory answers (notes.md 2026-12-03) | 2026-12-10 |
| Metis Andromeda | `andromeda.metis.io` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Metis Andromeda | `metis-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Metis Andromeda | `andromeda-explorer.metis.io` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26); NFT inventory answers (notes.md 2026-12-03) | 2026-12-10 |
| Flare | `flare-api.flare.network/ext/C/rpc` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Flare | `flare-explorer.flare.network` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26); NFT inventory answers (notes.md 2026-12-03) | 2026-12-10 |
| Katana | `rpc.katana.network` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| MegaETH | `mainnet.megaeth.com/rpc` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| MegaETH | `megaeth.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26); NFT inventory answers (notes.md 2026-12-03) | 2026-12-10 |
| Merlin Chain | `rpc.merlinchain.io` | evm-json-rpc | failed: balance, fee, token-balance, verification (no sample: no funded sender in recent blocks); network verified (2026-11-26) | 2026-12-10 |
| Merlin Chain | `scan.merlinchain.io` | blockscout | failed: history, token-history, token-discovery (no sample: no funded sender in recent blocks); network answered; its API cannot name its network (2026-11-26); NFT inventory answers (notes.md 2026-12-03) | 2026-12-10 |
| peaq | `quicknode1.peaq.xyz` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| peaq | `peaq-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Somnia | `api.infra.mainnet.somnia.network` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Somnia | `explorer.somnia.network` | blockscout | all claims pass; network https://explorer.somnia.network/api?modu (2026-11-26); NFT inventory answers (notes.md 2026-12-03) | 2026-12-10 |
| 0G | `evmrpc.0g.ai` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| 0G | `0g-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Tezos | `rpc.tzkt.io/mainnet` | tezos-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Tezos | `rpc.tzbeta.net` | tezos-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Tezos | `mainnet.smartpy.io` | tezos-rpc | balance, fee, verification pass; broadcast, which timed out again and answered nothing in 60 s after, is no longer claimed; network verified (2026-11-26) | 2026-12-10 |
| Tezos | `api.tzkt.io` | tzkt | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Tezos Shadownet | `rpc.shadownet.teztnets.com` | tezos-rpc | all claims pass; network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| Tezos Shadownet | `rpc.tzkt.io/shadownet` | tezos-rpc | all claims pass; network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| Tezos Shadownet | `shadownet.smartpy.io` | tezos-rpc | all claims pass; network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| Tezos Shadownet | `api.shadownet.tzkt.io` | tzkt | all claims pass; network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| Starknet | `starknet-rpc.publicnode.com` | starknet-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Starknet | `api.zan.top/public/starknet-mainnet` | starknet-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Hedera | `mainnet-public.mirrornode.hedera.com` | hedera-mirror | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Hedera | `mainnet-public.mirrornode.hedera.com/api/v1/network/nodes` | hedera-hapi | broadcast unchecked (gRPC submission, core's probe only, after the address book read); network verified (2026-11-26) | 2026-12-10 |
| Bitcoin | `blockstream.info/api` | esplora | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Bitcoin | `mempool.space/api` | esplora | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Bitcoin | `mempool.emzy.de/api` | esplora | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Bitcoin | `api.blockcypher.com/v1/btc/main` | blockcypher | all claims pass; network: all 3 attempts failed: HTTP 429 (2026-11-26) | 2026-12-10 |
| Bitcoin Testnet 3 | `blockstream.info/testnet/api` | esplora | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Bitcoin Testnet 3 | `mempool.space/testnet/api` | esplora | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Bitcoin Testnet 4 | `mempool.space/testnet4/api` | esplora | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Bitcoin Testnet 4 | `mempool.emzy.de/testnet4/api` | esplora | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Bitcoin Signet | `blockstream.info/signet/api` | esplora | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Bitcoin Signet | `mempool.space/signet/api` | esplora | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Bitcoin | `open-api.unisat.io` | unisat-open-api | all claims pass; network verified (2026-12-09) | 2026-12-10 |
| Bitcoin Testnet 3 | `open-api-testnet.unisat.io` | unisat-open-api | all claims pass; network verified (2026-12-09) | 2026-12-10 |
| Bitcoin Testnet 4 | `open-api-testnet4.unisat.io` | unisat-open-api | all claims pass; network verified (2026-12-09) | 2026-12-10 |
| Bitcoin Signet | `open-api-signet.unisat.io` | unisat-open-api | all claims pass; network: HTTP 403, unauthenticated requests refused (2026-12-09) | 2026-12-10 |
| Bitcoin Signet | `mempool.emzy.de/signet/api` | esplora | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| BSV | `api.whatsonchain.com/v1/bsv/main` | whatsonchain | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| BSV Testnet | `api.whatsonchain.com/v1/bsv/test` | whatsonchain | balance, history, utxo, verification unchecked (no sample: no address with a short history and an unspent output); the other claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Bitcoin Cash | `rest.bch.actorforth.org/v2` | bch-rest-v2 | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Bitcoin Cash | `blockbook.bch.zelcore.io` | blockbook | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Litecoin | `litecoinspace.org/api` | esplora | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Litecoin | `api.blockcypher.com/v1/ltc/main` | blockcypher | all claims pass; network: all 3 attempts failed: HTTP 429 (2026-11-26) | 2026-12-10 |
| Litecoin | `blockbook.ltc.zelcore.io` | blockbook | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Dogecoin | `api.blockcypher.com/v1/doge/main` | blockcypher | all claims pass; network https://api.blockcypher.com/v1/doge/main (2026-11-26) | 2026-12-10 |
| Dogecoin | `blockbook.doge.zelcore.io` | blockbook | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Dash | `api.blockcypher.com/v1/dash/main` | blockcypher | all claims pass; network https://api.blockcypher.com/v1/dash/main (2026-11-26) | 2026-12-10 |
| Zcash | `blockbook.zec.zelcore.io` | blockbook | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Zcash | `zec.rocks:443` | lightwalletd | history, broadcast, verification unchecked by the capability probe (gRPC: core's probe only); `GetTransaction` answers an unknown id `NotFound` and a mined one with its height (2026-12-12); network verified (2026-11-26) | 2026-12-12 |
| Zcash | `na.zec.rocks:443` | lightwalletd | history, broadcast, verification unchecked by the capability probe (gRPC: core's probe only); `GetTransaction` answers an unknown id `NotFound` and a mined one with its height (2026-12-12); network verified (2026-11-26) | 2026-12-12 |
| Zcash | `eu.zec.rocks:443` | lightwalletd | history, broadcast, verification unchecked by the capability probe (gRPC: core's probe only); `GetTransaction` answers an unknown id `NotFound` and a mined one with its height (2026-12-12); network verified (2026-11-26) | 2026-12-12 |
| Zcash Testnet | `testnet.zec.rocks:443` | lightwalletd | history, broadcast, verification unchecked by the capability probe (gRPC: core's probe only); `GetTransaction` answers an unknown id `NotFound` and a mined one with its height (2026-12-12); network verified (2026-11-26) | 2026-12-12 |
| Litecoin | `tcp://seed-a.litecoin.loshan.co.uk:9333` | litecoin-p2p | history unchecked (peer-to-peer: core's probe only); network verified (2026-11-26) | 2026-12-10 |
| Litecoin | `tcp://dnsseed.thrasher.io:9333` | litecoin-p2p | history unchecked (peer-to-peer: core's probe only); network verified (2026-11-26) | 2026-12-10 |
| Litecoin | `tcp://dnsseed.ltcpool.org:9333` | litecoin-p2p | history unchecked (peer-to-peer: core's probe only); network verified (2026-11-26) | 2026-12-10 |
| Litecoin Testnet | `tcp://dnsseed-testnet.thrasher.io:19335` | litecoin-p2p | history unchecked (peer-to-peer: core's probe only); network verified (2026-11-26) | 2026-12-10 |
| Bitcoin Gold | `blockbook.btg.zelcore.io` | blockbook | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Dash | `dash.atomicwallet.io` | blockbook | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Qtum | `qtum.atomicwallet.io` | blockbook | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Fractal Bitcoin | `mempool.fractalbitcoin.io/api` | esplora | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Fractal Bitcoin | `open-api-fractal.unisat.io` | unisat-open-api | failed: verification (UniSat code -1, "get tx failed"); all claims pass; network verified (2026-12-09) | 2026-12-10 |
| eCash | `chronik.e.cash` | chronik | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| eCash | `chronik-native1.fabien.cash` | chronik | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| eCash | `chronik-native2.fabien.cash` | chronik | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| DigiByte | `digiexplorer.info/api` | esplora | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| DigiByte | `digibyte.atomicwallet.io` | blockbook | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| DigiByte | `blockbook.dgb.zelcore.io` | blockbook | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| TRON | `api.trongrid.io/v1/accounts` | trongrid-v1 | failed: token-history (HTTP 429, TronGrid's keyless rate limit); all claims pass, asked alone; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| TRON | `api.trongrid.io` | tron-http | failed: fee, broadcast (HTTP 429, TronGrid's keyless rate limit); all claims pass, asked alone; network: all 3 attempts failed: HTTP 429 (2026-11-26) | 2026-12-10 |
| TRON | `tron-rpc.publicnode.com` | tron-http | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| TRON Nile | `nile.trongrid.io/v1/accounts` | trongrid-v1 | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| TRON Nile | `nile.trongrid.io` | tron-http | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Solana | `api.mainnet-beta.solana.com` | solana-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Solana | `solana-rpc.publicnode.com` | solana-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Solana Devnet | `api.devnet.solana.com` | solana-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| XRP Ledger | `s1.ripple.com:51234` | xrpl-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| XRP Ledger | `s2.ripple.com:51234` | xrpl-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| XRP Ledger | `xrplcluster.com` | xrpl-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| XRP Ledger Testnet | `s.altnet.rippletest.net:51234` | xrpl-json-rpc | failed: token-history (`account_tx` listed no transactions for an active account); network verified (2026-11-26) | 2026-12-10 |
| XRP Ledger Testnet | `testnet.xrpl-labs.com` | xrpl-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Cardano | `api.koios.rest/api/v1` | koios | staking not probed (the probe has no staking check); the other claims pass; network verified (2026-11-26) | 2026-12-10 |
| Cardano | `graph.xray.app/output/services/koios/mainnet/api/v1` | koios | staking not probed (the probe has no staking check); the other claims pass; network verified (2026-11-26) | 2026-12-10 |
| Cardano Preprod | `preprod.koios.rest/api/v1` | koios | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Aptos | `api.mainnet.aptoslabs.com/v1` | aptos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Aptos | `mainnet.aptoslabs.com/v1` | aptos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Aptos Testnet | `api.testnet.aptoslabs.com/v1` | aptos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Algorand | `mainnet-api.4160.nodely.dev` | algod | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Algorand | `mainnet-api.algonode.cloud` | algod | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| TON | `toncenter.com/api/v2` | toncenter-v2 | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| TON | `toncenter.com/api/v3` | toncenter-v3 | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| TON Testnet | `testnet.toncenter.com/api/v2` | toncenter-v2 | failed: broadcast (HTTP 429); all claims pass, asked alone; network verified (2026-11-26) | 2026-12-10 |
| TON Testnet | `testnet.toncenter.com/api/v3` | toncenter-v3 | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Sui | `graphql.mainnet.sui.io/graphql` | sui-graphql | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Sui | `api.zan.top/public/sui-mainnet/graphql` | sui-graphql | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Sui Testnet | `graphql.testnet.sui.io/graphql` | sui-graphql | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Sui Testnet | `api.zan.top/public/sui-testnet/graphql` | sui-graphql | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| NEAR | `rpc.mainnet.near.org` | near-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| NEAR | `free.rpc.fastnear.com` | near-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| NEAR | `api.nearblocks.io/v3` | nearblocks | token-discovery: a page of fewer rows than asked for, without `meta`, which core now reads as the last; every other claim passes; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| NEAR | `api.fastnear.com` | fastnear | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| NEAR Testnet | `rpc.testnet.near.org` | near-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| NEAR Testnet | `test.rpc.fastnear.com` | near-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| NEAR Testnet | `api-testnet.nearblocks.io/v3` | nearblocks | token-history: a page of fewer rows than asked for, without `meta`, which core now reads as the last; failed: token-discovery (HTTP 429); network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Polkadot Asset Hub | `asset-hub-polkadot-rpc.n.dwellir.com` | substrate-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Polkadot Asset Hub | `polkadot-asset-hub-rpc.polkadot.io` | substrate-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Polkadot Asset Hub | `statemint.api.onfinality.io/public` | substrate-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Westend Asset Hub | `westend-asset-hub-rpc.polkadot.io` | substrate-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Kusama Asset Hub | `kusama-asset-hub-rpc.polkadot.io` | substrate-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Kusama Asset Hub | `asset-hub-kusama-rpc.n.dwellir.com` | substrate-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Kusama Asset Hub | `ksm-rpc.stakeworld.io/assethub` | substrate-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Astar | `rpc.astar.network` | substrate-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Astar | `astar.api.onfinality.io/public` | substrate-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Stellar | `horizon.stellar.org` | horizon | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Stellar | `horizon.stellar.lobstr.co` | horizon | failed: verification (HTTP 404 for a transaction older than the ledgers it keeps); history and token-history, 404 for an account with no payment in those ledgers, are no longer claimed: it keeps about a month (553,661 ledgers, against Stellar's own Horizon's 6.3 million); every other claim passes; network verified (2026-11-26) | 2026-12-10 |
| Stellar Testnet | `horizon-testnet.stellar.org` | horizon | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Monero | `xmr-node.cakewallet.com:18081` | monero-daemon-rpc | all claims pass; network verified (2026-11-26); read over HTTPS since 2026-12-12, when core's probe reached it there and it answered as mainnet, synchronized | 2026-12-12 |
| Monero Stagenet | `stagenet.xmr-tw.org:38081` | monero-daemon-rpc | all claims pass; network verified (2026-11-26); plain HTTP only (2026-12-12) | 2026-12-12 |
| Monero Stagenet | `node.monerodevs.org:38089` | monero-daemon-rpc | all claims pass; network verified (2026-11-26); plain HTTP only (2026-12-12) | 2026-12-12 |
| Monero Stagenet | `node2.monerodevs.org:38089` | monero-daemon-rpc | all claims pass; network verified (2026-11-26); plain HTTP only (2026-12-12) | 2026-12-12 |
| Internet Computer | `icp-api.io` | icp-replica | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Internet Computer | `rosetta-api.internetcomputer.org` | icp-rosetta | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Ethereum | `ethereum-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Ethereum | `eth.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Ethereum Sepolia | `ethereum-sepolia-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Ethereum Hoodi | `ethereum-hoodi-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Ethereum Hoodi | `1rpc.io/hoodi` | evm-json-rpc | failed: broadcast, token-balance, verification (1rpc: "usage limit for your current plan"); network: evm-json-rpc rpc error (2026-11-26) | 2026-12-10 |
| Ethereum Classic | `etc.etcdesktop.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Ethereum Classic | `etc.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Ethereum Classic Mordor | `rpc.mordor.etccooperative.org` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Ethereum Classic Mordor | `geth-mordor.etc-network.info` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Arbitrum One | `arbitrum-one-rpc.publicnode.com` | evm-json-rpc | failed: verification (HTTP 403, a receipt refused as an archive request, a transaction in the latest block's too), no longer claimed; every other claim passes; network verified (2026-11-26) | 2026-12-10 |
| Arbitrum One | `arb1.arbitrum.io/rpc` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Arbitrum One | `1rpc.io/arb` | evm-json-rpc | all claims pass; network: evm-json-rpc rpc error (2026-11-26) | 2026-12-10 |
| Arbitrum Sepolia | `arbitrum-sepolia-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| OP Mainnet | `mainnet.optimism.io` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| OP Mainnet | `optimism-rpc.publicnode.com` | evm-json-rpc | failed: verification (HTTP 403, a receipt refused as an archive request, a transaction in the latest block's too), no longer claimed; every other claim passes; network verified (2026-11-26) | 2026-12-10 |
| OP Mainnet | `1rpc.io/op` | evm-json-rpc | all claims pass; network: evm-json-rpc rpc error (2026-11-26) | 2026-12-10 |
| OP Sepolia | `optimism-sepolia-rpc.publicnode.com` | evm-json-rpc | token-balance unchecked (no ERC-20 to read: none catalogued or seen); the other claims pass; network verified (2026-11-26) | 2026-12-10 |
| BNB Smart Chain | `bsc-dataseed.bnbchain.org` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| BNB Smart Chain | `bsc-dataseed1.binance.org` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| BNB Smart Chain | `bsc-dataseed1.defibit.io` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| BNB Smart Chain | `bsc-dataseed1.ninicoin.io` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| BNB Smart Chain | `bsc-rpc.publicnode.com` | evm-json-rpc | failed: verification (receipt of an unknown hash: HTTP 403, archive requests need a personal token); network verified (2026-11-26) | 2026-12-10 |
| BNB Smart Chain | `1rpc.io/bnb` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification (1rpc: "usage limit for your current plan"); network: evm-json-rpc rpc error (2026-11-26) | 2026-12-10 |
| BNB Smart Chain Testnet | `bsc-testnet-rpc.publicnode.com` | evm-json-rpc | all claims pass, the fee with BNB testnet's own 0.1 gwei tip floor, which the probe had taken from BNB Chain (none); token-balance unchecked (no ERC-20 to read: none catalogued or seen); network verified (2026-11-26) | 2026-12-10 |
| Avalanche C-Chain | `api.avax.network/ext/bc/C/rpc` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Avalanche C-Chain | `avalanche-c-chain-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Avalanche C-Chain | `1rpc.io/avax/c` | evm-json-rpc | all claims pass; network: evm-json-rpc rpc error (2026-11-26) | 2026-12-10 |
| Avalanche Fuji C-Chain | `avalanche-fuji-c-chain-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| HyperEVM | `rpc.hyperliquid.xyz/evm` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| HyperEVM | `hyperliquid-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| HyperEVM | `1rpc.io/hyperliquid` | evm-json-rpc | all claims pass; network: evm-json-rpc rpc error (2026-11-26) | 2026-12-10 |
| HyperEVM Testnet | `rpc.hyperliquid-testnet.xyz/evm` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| HyperEVM Testnet | `hyperliquid-testnet.drpc.org` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Base | `base-rpc.publicnode.com` | evm-json-rpc | failed: verification (receipt of an unknown hash: HTTP 403, archive requests need a personal token); network verified (2026-11-26) | 2026-12-10 |
| Base | `mainnet.base.org` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Base | `1rpc.io/base` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification (1rpc: "usage limit for your current plan"); network: evm-json-rpc rpc error (2026-11-26) | 2026-12-10 |
| Base Sepolia | `base-sepolia-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Linea | `linea-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Linea | `rpc.linea.build` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Linea | `1rpc.io/linea` | evm-json-rpc | all claims pass; network: evm-json-rpc rpc error (2026-11-26) | 2026-12-10 |
| Scroll | `scroll-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Scroll | `rpc.scroll.io` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Scroll | `1rpc.io/scroll` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification (1rpc: "usage limit for your current plan"); network: evm-json-rpc rpc error (2026-11-26) | 2026-12-10 |
| Mantle | `mantle-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Mantle | `rpc.mantle.xyz` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Polygon PoS | `polygon-bor-rpc.publicnode.com` | evm-json-rpc | failed: verification (receipt of an unknown hash: HTTP 403, archive requests need a personal token); network verified (2026-11-26) | 2026-12-10 |
| Polygon PoS | `1rpc.io/matic` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification (1rpc: "usage limit for your current plan"); network: evm-json-rpc rpc error (2026-11-26) | 2026-12-10 |
| Polygon PoS Amoy | `polygon-amoy-bor-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Linea Sepolia | `linea-sepolia-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Celo Sepolia | `forno.celo-sepolia.celo-testnet.org` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Cronos EVM Testnet | `evm-t3.cronos.org` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| ZKsync Era Sepolia | `sepolia.era.zksync.dev` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Sonic Testnet | `rpc.testnet.soniclabs.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Ink Sepolia | `rpc-gel-sepolia.inkonchain.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Ink Sepolia | `ink-sepolia-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| X Layer Testnet | `testrpc.xlayer.tech/terigon` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| X Layer Testnet | `xlayertestrpc.okx.com/terigon` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| 0G Galileo | `evmrpc-testnet.0g.ai` | evm-json-rpc | failed: balance, fee, token-balance, verification (no sample: no funded sender in recent blocks); network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| 0G Galileo | `0g-galileo-testnet.drpc.org` | evm-json-rpc | failed: balance, fee, token-balance, verification (no sample: no funded sender in recent blocks); network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| 0G Galileo | `16602.rpc.thirdweb.com` | evm-json-rpc | failed: balance, token-balance, verification (no sample: no funded sender in recent blocks); network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| Decred | `dcrdata.decred.org/insight/api` | insight | failed: broadcast (timed out, then a TLS error); balance, history, utxo, verification unchecked (no sample: TLS handshakes refused with a decode error, and timeouts); core and curl reach it, so the refusals are the probe's own TLS; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Kaspa | `api.kaspa.org` | kaspa-rest | balance, history, utxo, verification unchecked (no sample: no address with a short history and an unspent output); the other claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Kaspa Testnet 10 | `api-tn10.kaspa.org` | kaspa-rest | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| VeChainThor | `mainnet.vechain.org` | thor-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| VeChainThor | `mainnet.vecha.in` | thor-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| VeChainThor | `mainnetc1.vechain.network` | thor-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| VeChainThor | `mainnetc2.vechain.network` | thor-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| VeChainThor | `node-mainnet.vechain.energy` | thor-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Sei | `evm-rpc.sei-apis.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Sei | `sei-evm-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Celo | `forno.celo.org` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Celo | `celo-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Celo | `1rpc.io/celo` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification (1rpc: "usage limit for your current plan"); network: evm-json-rpc rpc error (2026-11-26) | 2026-12-10 |
| Cronos EVM | `evm.cronos.org` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Cronos EVM | `cronos-evm-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Cronos EVM | `1rpc.io/cro` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification (1rpc: "usage limit for your current plan"); network: evm-json-rpc rpc error (2026-11-26) | 2026-12-10 |
| opBNB | `opbnb-mainnet-rpc.bnbchain.org` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| opBNB | `opbnb-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| opBNB | `1rpc.io/opbnb` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification (1rpc: "usage limit for your current plan"); network: evm-json-rpc rpc error (2026-11-26) | 2026-12-10 |
| ZKsync Era | `mainnet.era.zksync.io` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| ZKsync Era | `1rpc.io/zksync2-era` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification (1rpc: "usage limit for your current plan"); network: evm-json-rpc rpc error (2026-11-26) | 2026-12-10 |
| Sonic | `rpc.soniclabs.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Sonic | `sonic-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Sonic | `1rpc.io/sonic` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification (1rpc: "usage limit for your current plan"); network: evm-json-rpc rpc error (2026-11-26) | 2026-12-10 |
| Berachain | `rpc.berachain.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Berachain | `berachain-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Unichain | `mainnet.unichain.org` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Unichain | `unichain-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Unichain | `1rpc.io/unichain` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification (1rpc: "usage limit for your current plan"); network: evm-json-rpc rpc error (2026-11-26) | 2026-12-10 |
| Ink | `rpc-gel.inkonchain.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Ink | `ink-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| X Layer | `rpc.xlayer.tech` | evm-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Bittensor | `entrypoint-finney.opentensor.ai` | substrate-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| OP Mainnet | `explorer.optimism.io` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Scroll | `scroll.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Celo | `celo.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| ZKsync Era | `zksync.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Unichain | `unichain.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Ink | `explorer.inkonchain.com` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Avalanche C-Chain | `api.routescan.io/v2/network/mainnet/evm/43114/etherscan` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26); `getLogs` answers 100 rows without an `offset` (notes.md 2026-12-03) | 2026-12-10 |
| Mantle | `api.routescan.io/v2/network/mainnet/evm/5000/etherscan` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26); `getLogs` answers 100 rows without an `offset` (notes.md 2026-12-03) | 2026-12-10 |
| Ethereum Sepolia | `eth-sepolia.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Ethereum Hoodi | `eth-hoodi.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Ethereum Classic Mordor | `etc-mordor.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| OP Sepolia | `testnet-explorer.optimism.io` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Base Sepolia | `base-sepolia.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Avalanche Fuji C-Chain | `api.routescan.io/v2/network/testnet/evm/43113/etherscan` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26); `getLogs` answers 100 rows without an `offset` (notes.md 2026-12-03) | 2026-12-10 |
| Celo Sepolia | `celo-sepolia.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| ZKsync Era Sepolia | `zksync-sepolia.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Ink Sepolia | `explorer-sepolia.inkonchain.com` | blockscout | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Aptos | `api.mainnet.aptoslabs.com/v1/graphql` | aptos-indexer | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Aptos Testnet | `api.testnet.aptoslabs.com/v1/graphql` | aptos-indexer | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Algorand | `mainnet-idx.4160.nodely.dev` | algorand-indexer | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Algorand | `mainnet-idx.algonode.cloud` | algorand-indexer | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Cosmos Hub | `cosmos-rest.publicnode.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Cosmos Hub | `cosmos-api.polkachu.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Celestia | `celestia-api.polkachu.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Celestia | `public-celestia-lcd.numia.xyz` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| dYdX Chain | `dydx-rest.publicnode.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| dYdX Chain | `dydx-api.polkachu.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| dYdX Chain | `dydx-rest.kingnodes.com` | cosmos-rest | failed: fee (the simulation's timeout height a block behind the node); all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Terra | `terra-rest.publicnode.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Terra | `terra-api.polkachu.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Kava | `kava-rest.publicnode.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Kava | `kava-api.polkachu.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Injective | `injective-rest.publicnode.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Injective | `injective-api.polkachu.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Injective | `sentry.lcd.injective.network` | cosmos-rest | failed: history (a search below the node's lowest kept block, HTTP 500 code 13); network verified (2026-11-26) | 2026-12-10 |
| Akash | `akash-rest.publicnode.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Akash | `akash-api.polkachu.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Akash | `api.akashnet.net` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Akash | `rest-akash.ecostake.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Babylon Genesis | `babylon-rest.publicnode.com` | cosmos-rest | staking passes (notes.md 2026-12-09); the other claims pass; network verified (2026-12-09) | 2026-12-10 |
| Babylon Genesis | `api.babylon.validatus.com` | cosmos-rest | staking passes (notes.md 2026-12-09); the other claims pass; network verified (2026-12-09) | 2026-12-10 |
| Osmosis | `lcd.osmosis.zone` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Osmosis | `osmosis-rest.publicnode.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Osmosis | `osmosis-api.polkachu.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Dymension | `dymension-api.polkachu.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Dymension | `api.dymension.nodestake.org` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Dymension | `dymension-mainnet-api.crouton.digital` | cosmos-rest | failed: history (a search below the node's lowest kept block, HTTP 500 code 13); network verified (2026-11-26) | 2026-12-10 |
| Saga | `saga-rest.publicnode.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Saga | `saga-api.polkachu.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Saga | `api.saga.nodestake.org` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Allora | `allora-api.polkachu.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Allora | `allora-api.mainnet.allora.network` | cosmos-rest | failed: history (a search below the node's lowest kept block, HTTP 500 code 13); network verified (2026-11-26) | 2026-12-10 |
| BandChain | `band-api.polkachu.com` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| BandChain | `laozi1.bandchain.org/api` | cosmos-rest | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Cosmos Hub Testnet | `rest.provider-sentry-01.hub-testnet.polypore.xyz` | cosmos-rest | failed: history (the sent search timed out); network, balance and send build through the CLI (services.json, 2026-11-30) | 2026-12-10 |
| Cosmos Hub Testnet | `rest.provider-sentry-02.hub-testnet.polypore.xyz` | cosmos-rest | failed: history (the sent search timed out); network, balance and send build through the CLI (services.json, 2026-11-30) | 2026-12-10 |
| Cosmos Hub Testnet | `cosmos-testnet-api.polkachu.com` | cosmos-rest | failed: fee (the simulation's sequence one behind the account's); all claims pass; network, balance and send build through the CLI (services.json, 2026-11-30) | 2026-12-10 |
| Cosmos Hub Testnet | `cosmos-testnet-api.itrocket.net` | cosmos-rest | failed: history (the sent search timed out); network, balance and send build through the CLI (services.json, 2026-11-30) | 2026-12-10 |
| Cosmos Hub Testnet | `cosmos.api.testnet.cumulo.me` | cosmos-rest | all claims pass; network, balance and send build through the CLI (services.json, 2026-11-30) | 2026-12-10 |
| Osmosis Testnet | `lcd.osmotest5.osmosis.zone` | cosmos-rest | all claims pass; network, balance and send build through the CLI (services.json, 2026-11-30) | 2026-12-10 |
| Osmosis Testnet | `lcd.testnet.osmosis.zone` | cosmos-rest | all claims pass; network, balance and send build through the CLI (services.json, 2026-11-30) | 2026-12-10 |
| Injective Testnet | `testnet.sentry.lcd.injective.network` | cosmos-rest | failed: history (a search below the node's lowest kept block, HTTP 500 code 13); network, balance and send build through the CLI (services.json, 2026-11-30) | 2026-12-10 |
| Injective Testnet | `k8s.testnet.lcd.injective.network` | cosmos-rest | failed: history (a search below the node's lowest kept block, HTTP 500 code 13); network, balance and send build through the CLI (services.json, 2026-11-30) | 2026-12-10 |
| Injective Testnet | `injective-testnet-rest.publicnode.com` | cosmos-rest | all claims pass; network, balance and send build through the CLI (services.json, 2026-11-30) | 2026-12-10 |
| Injective Testnet | `injective-testnet-api.polkachu.com` | cosmos-rest | all claims pass; network, balance and send build through the CLI (services.json, 2026-11-30) | 2026-12-10 |
| Peercoin | `blockbook.peercoin.net` | blockbook | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Peercoin Testnet | `tblockbook.peercoin.net` | blockbook | balance, history, utxo, verification unchecked (no sample: no address with a short history and an unspent output); the other claims pass; network verified (2026-11-26) | 2026-12-10 |
| Filecoin | `api.node.glif.io/rpc/v1` | lotus-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Filecoin | `filfox.info/rpc/v1` | lotus-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Filecoin | `filecoin.drpc.org` | lotus-json-rpc | all claims pass; network verified (2026-11-26) | 2026-12-10 |
| Filecoin | `filfox.info/api/v1` | filfox | all claims pass; network answered; its API cannot name its network (2026-11-26) | 2026-12-10 |
| Algorand TestNet | `testnet-api.4160.nodely.dev` | algod | failed: balance, fee, broadcast, verification (no sample: no payment in the indexer's last ten rounds); network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| Algorand TestNet | `testnet-api.algonode.cloud` | algod | failed: balance, fee, broadcast, verification (no sample: no payment in the indexer's last ten rounds); network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| Algorand TestNet | `testnet-idx.4160.nodely.dev` | algorand-indexer | failed: history (no sample: no payment in the indexer's last ten rounds); network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| Algorand TestNet | `testnet-idx.algonode.cloud` | algorand-indexer | failed: history (no sample: no payment in the indexer's last ten rounds); network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| Hedera Testnet | `testnet.mirrornode.hedera.com` | hedera-mirror | all claims pass; network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| Hedera Testnet | `testnet.mirrornode.hedera.com/api/v1/network/nodes` | hedera-hapi | broadcast unchecked (gRPC submission, core's probe only, after the address book read); network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| Starknet Sepolia | `starknet-sepolia-rpc.publicnode.com` | starknet-json-rpc | all claims pass; network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| Starknet Sepolia | `api.zan.top/public/starknet-sepolia` | starknet-json-rpc | all claims pass; network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| Starknet Sepolia | `starknet-sepolia.drpc.org` | starknet-json-rpc | all claims pass; network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| Filecoin Calibration | `api.calibration.node.glif.io/rpc/v1` | lotus-json-rpc | failed: balance, fee, broadcast, verification (no sample: no secp256k1 FIL transfer in 35 tipsets); network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| Filecoin Calibration | `calibration.filfox.info/rpc/v1` | lotus-json-rpc | failed: balance, fee, broadcast, verification (no sample: no secp256k1 FIL transfer in 35 tipsets); network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| Filecoin Calibration | `filecoin-calibration.drpc.org` | lotus-json-rpc | failed: balance, fee, broadcast, verification (no sample: no secp256k1 FIL transfer in 35 tipsets); network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| Filecoin Calibration | `calibration.filfox.info/api/v1` | filfox | failed: history (no sample: no secp256k1 FIL transfer in 35 tipsets); network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| VeChainThor Testnet | `testnet.vechain.org` | thor-rest | failed: balance, history, token-history, token-balance, fee, broadcast, verification (no sample: no recent VET sender with token transfers); network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |
| VeChainThor Testnet | `testnetc1.vechain.network` | thor-rest | failed: balance, history, token-history, token-balance, fee, broadcast, verification (no sample: no recent VET sender with token transfers); network check and reads with its network (../networks/notes.md, 2026-11-30) | 2026-12-10 |

## Candidates left out

Providers checked for a network with no built-in indexer, and not added: none
serves its network through an API core reads for it
([notes.md](notes.md#six-utxo-test-networks-without-an-indexer-2026-12-11)).

| Network | Candidate | API | Source | Result | Checked |
|---|---|---|---|---|---|
| Litecoin Testnet | `testnetscan.com/ltc-testnet/api` | esplora | [testnetscan.com/docs](https://testnetscan.com/docs) | failed: its Litecoin node down by its own health route; every read HTTP 503 or no answer, broadcast "node unavailable"; core's network check timed out | 2026-12-11 |
| Litecoin Testnet | `litecoinspace.org/testnet/api` | esplora | the catalog until 2026-12-10 | failed: HTTP 502 | 2026-12-11 |
| Litecoin Testnet | `api.blockcypher.com/v1/ltc/test` | blockcypher | [BlockCypher's API](https://www.blockcypher.com/dev/) | no Litecoin test network: HTTP 404 | 2026-12-11 |
| Litecoin Testnet | `api.bitcore.io/api/LTC/testnet` | Bitcore (no adapter) | [BitPay's Bitcore](https://github.com/bitpay/bitcore) | answers keyless as the network (genesis core's); not an API core reads | 2026-12-11 |
| Bitcoin Cash Testnet 3 | `api.bitcore.io/api/BCH/testnet` | Bitcore (no adapter) | [BitPay's Bitcore](https://github.com/bitpay/bitcore) | another network: Bitcoin Cash testnet4 | 2026-12-11 |
| Bitcoin Cash Testnet 3 | `testnet3.fullstack.cash/v4` | bch-api | web search | failed: every route answers its website's page | 2026-12-11 |
| Bitcoin Cash Testnet 3 | `trest.bitcoin.com/v2` | bch-rest-v2 | web search | failed: redirects to bitcoin.com | 2026-12-11 |
| Bitcoin Cash Testnet 3 | `blockexplorer.cash` | none | web search | no API: `/api/v2` and `/testnet3/api/v2` HTTP 404 | 2026-12-11 |
| Bitcoin Cash Testnet 3 | `tbch.loping.net` | btc-rpc-explorer | web search | no Blockbook route: HTTP 404 | 2026-12-11 |
| Dogecoin Testnet | `api.blockcypher.com/v1/doge/test` | blockcypher | [BlockCypher's API](https://www.blockcypher.com/dev/) | no Dogecoin test network: HTTP 404 | 2026-12-11 |
| Dogecoin Testnet | `doge-electrs-testnet-demo.qed.me` | esplora (not Dogecoin's) | [dogecoin/dogecoin#3626](https://github.com/dogecoin/dogecoin/discussions/3626) | failed: HTTP 522 | 2026-12-11 |
| Dogecoin Testnet | `api.bitcore.io/api/DOGE/testnet` | Bitcore (no adapter) | [BitPay's Bitcore](https://github.com/bitpay/bitcore) | answers keyless as the network, its heights one below the chain's; not an API core reads | 2026-12-11 |
| Zcash Testnet | none | blockbook | [Zcash's explorer directory](https://forum.zcashcommunity.com/t/block-explorer-directory/52158) | no testnet Blockbook found | 2026-12-11 |
| Decred Testnet 3 | `testnet.dcrdata.org/insight/api` | insight | [Decred's testnet docs](https://devdocs.decred.org/environments/testnet/) | failed: HTTP 503, then no answer | 2026-12-11 |
| Dash Testnet | `insight.testnet.networks.dash.org/insight-api` | Bitcore Insight (core's Insight is Decred's) | [Dash's docs](https://docs.dash.org/en/stable/docs/user/developers/testnet.html) | answers keyless as the network (genesis Dash Core's); not an API core reads for Dash | 2026-12-11 |
| Dash Testnet | `api.blockcypher.com/v1/dash/test` | blockcypher | [BlockCypher's API](https://www.blockcypher.com/dev/) | no Dash test network: HTTP 404 | 2026-12-11 |
| Dash Testnet | `api.chain49.com/dash-testnet` | blockbook | web search | failed: HTTP 404 without a key | 2026-12-11 |
