# Endpoints

Every built-in endpoint in `core/data/endpoints.toml` and its newest check,
read-only and without credentials. The full check (2026-11-26) asked each
endpoint its network through core, and exercised each capability it claims
with the requests Spectra's adapter makes; a broadcast route was sent a
payload that decodes to no transaction. Endpoints added since were checked
with their networks.

| File | What it holds |
|---|---|
| [capabilities.json](capabilities.json) | Per endpoint, each claimed capability exercised and its answer. |
| [identity.json](identity.json) | Per endpoint, the network it answered as, through core. |
| [baseline-probe.json](baseline-probe.json) | The health probe as it was before the 2026-11-26 corrections. |
| [services.json](services.json) | Checks of particular services: Cosmos clients, EVM fee history, Litecoin MWEB, Cardano assets, issued assets, NFTs, Zcash shielded, Monero, NearBlocks, toncenter. |
| [probe/](probe/) | The capability probe. Run it again from the repository root with `python3 -B audits/endpoints/probe --out capabilities.json`. |
| [notes.md](notes.md) | What each check found. |

| Network | Endpoint | API | Result | Checked |
|---|---|---|---|---|
| Plasma | `rpc.plasma.to` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Monad | `rpc.monad.xyz` | evm-json-rpc | failed: broadcast; network verified | 2026-11-26 |
| Monad | `rpc1.monad.xyz` | evm-json-rpc | failed: broadcast; network verified | 2026-11-26 |
| World Chain | `worldchain-mainnet.g.alchemy.com/public` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| World Chain | `worldchain-mainnet.explorer.alchemy.com` | blockscout | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Kaia | `public-en.node.kaia.io` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| XDC Network | `rpc.xinfin.network` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| XDC Network | `erpc.xinfin.network` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Robinhood Chain | `rpc.mainnet.chain.robinhood.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Kava EVM | `evm.kava-rpc.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Kava EVM | `evm.kava.io` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Chiliz Chain | `rpc.chiliz.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Chiliz Chain | `chiliz-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Chiliz Chain | `scan-api.chiliz.com` | blockscout | all claims pass; network answered; its API cannot name its network; NFT inventory answers (notes.md 2026-12-03) | 2026-12-03 |
| Stable | `rpc.stable.xyz` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Arc | `rpc.mainnet.arc.io` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Arc | `rpc.drpc.mainnet.arc.io` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Manta Pacific | `pacific-rpc.manta.network/http` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Manta Pacific | `pacific-explorer.manta.network` | blockscout | all claims pass; network answered; its API cannot name its network; NFT inventory answers (notes.md 2026-12-03) | 2026-12-03 |
| Metis Andromeda | `andromeda.metis.io` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Metis Andromeda | `metis-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Metis Andromeda | `andromeda-explorer.metis.io` | blockscout | all claims pass; network answered; its API cannot name its network; NFT inventory answers (notes.md 2026-12-03) | 2026-12-03 |
| Flare | `flare-api.flare.network/ext/C/rpc` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Flare | `flare-explorer.flare.network` | blockscout | all claims pass; network answered; its API cannot name its network; NFT inventory answers (notes.md 2026-12-03) | 2026-12-03 |
| Katana | `rpc.katana.network` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| MegaETH | `mainnet.megaeth.com/rpc` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| MegaETH | `megaeth.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network; NFT inventory answers (notes.md 2026-12-03) | 2026-12-03 |
| Merlin Chain | `rpc.merlinchain.io` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Merlin Chain | `scan.merlinchain.io` | blockscout | all claims pass; network answered; its API cannot name its network; NFT inventory answers (notes.md 2026-12-03) | 2026-12-03 |
| peaq | `quicknode1.peaq.xyz` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| peaq | `peaq-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Somnia | `api.infra.mainnet.somnia.network` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Somnia | `explorer.somnia.network` | blockscout | all claims pass; network https://explorer.somnia.network/api?modu; NFT inventory answers (notes.md 2026-12-03) | 2026-12-03 |
| 0G | `evmrpc.0g.ai` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| 0G | `0g-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Tezos | `rpc.tzkt.io/mainnet` | tezos-rpc | all claims pass; network verified | 2026-11-26 |
| Tezos | `rpc.tzbeta.net` | tezos-rpc | all claims pass; network verified | 2026-11-26 |
| Tezos | `mainnet.smartpy.io` | tezos-rpc | all claims pass; network verified | 2026-11-26 |
| Tezos | `api.tzkt.io` | tzkt | all claims pass; network verified | 2026-11-26 |
| Tezos Shadownet | `rpc.shadownet.teztnets.com` | tezos-rpc | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| Tezos Shadownet | `rpc.tzkt.io/shadownet` | tezos-rpc | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| Tezos Shadownet | `shadownet.smartpy.io` | tezos-rpc | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| Tezos Shadownet | `api.shadownet.tzkt.io` | tzkt | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| Starknet | `starknet-rpc.publicnode.com` | starknet-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network verified | 2026-11-26 |
| Starknet | `api.zan.top/public/starknet-mainnet` | starknet-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network verified | 2026-11-26 |
| Hedera | `mainnet-public.mirrornode.hedera.com` | hedera-mirror | all claims pass; network verified | 2026-11-26 |
| Hedera | `mainnet-public.mirrornode.hedera.com/api/v1/network/nodes` | hedera-hapi | failed: ; network verified | 2026-11-26 |
| Bitcoin | `blockstream.info/api` | esplora | all claims pass; network verified | 2026-11-26 |
| Bitcoin | `mempool.space/api` | esplora | all claims pass; network verified | 2026-11-26 |
| Bitcoin | `mempool.emzy.de/api` | esplora | all claims pass; network verified | 2026-11-26 |
| Bitcoin | `api.blockcypher.com/v1/btc/main` | blockcypher | failed: balance, history, utxo, fee, broadcast, verification; network network: all 3 attempts failed: HTTP 429 | 2026-11-26 |
| Bitcoin Testnet 3 | `blockstream.info/testnet/api` | esplora | all claims pass; network verified | 2026-11-26 |
| Bitcoin Testnet 3 | `mempool.space/testnet/api` | esplora | all claims pass; network verified | 2026-11-26 |
| Bitcoin Testnet 4 | `mempool.space/testnet4/api` | esplora | all claims pass; network verified | 2026-11-26 |
| Bitcoin Testnet 4 | `mempool.emzy.de/testnet4/api` | esplora | all claims pass; network verified | 2026-11-26 |
| Bitcoin Signet | `blockstream.info/signet/api` | esplora | all claims pass; network verified | 2026-11-26 |
| Bitcoin Signet | `mempool.space/signet/api` | esplora | all claims pass; network verified | 2026-11-26 |
| Bitcoin | `open-api.unisat.io` | unisat-open-api | all claims pass; network verified | 2026-12-09 |
| Bitcoin Testnet 3 | `open-api-testnet.unisat.io` | unisat-open-api | all claims pass; network verified | 2026-12-09 |
| Bitcoin Testnet 4 | `open-api-testnet4.unisat.io` | unisat-open-api | all claims pass; network verified | 2026-12-09 |
| Bitcoin Signet | `open-api-signet.unisat.io` | unisat-open-api | failed: verification, ordinals; network: HTTP 403, unauthenticated requests refused | 2026-12-09 |
| Bitcoin Signet | `mempool.emzy.de/signet/api` | esplora | all claims pass; network verified | 2026-11-26 |
| BSV | `api.whatsonchain.com/v1/bsv/main` | whatsonchain | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| BSV Testnet | `api.whatsonchain.com/v1/bsv/test` | whatsonchain | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Bitcoin Cash | `rest.bch.actorforth.org/v2` | bch-rest-v2 | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Bitcoin Cash | `blockbook.bch.zelcore.io` | blockbook | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Litecoin | `litecoinspace.org/api` | esplora | all claims pass; network verified | 2026-11-26 |
| Litecoin | `api.blockcypher.com/v1/ltc/main` | blockcypher | failed: balance, history, utxo, fee, broadcast, verification; network network: all 3 attempts failed: HTTP 429 | 2026-11-26 |
| Litecoin | `blockbook.ltc.zelcore.io` | blockbook | all claims pass; network verified | 2026-11-26 |
| Litecoin Testnet | `litecoinspace.org/testnet/api` | esplora | all claims pass; network verified | 2026-11-26 |
| Dogecoin | `api.blockcypher.com/v1/doge/main` | blockcypher | failed: balance, history, utxo, broadcast, verification; network https://api.blockcypher.com/v1/doge/main | 2026-11-26 |
| Dogecoin | `blockbook.doge.zelcore.io` | blockbook | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Dash | `api.blockcypher.com/v1/dash/main` | blockcypher | failed: balance, history, utxo, broadcast, verification; network https://api.blockcypher.com/v1/dash/main | 2026-11-26 |
| Zcash | `blockbook.zec.zelcore.io` | blockbook | all claims pass; network verified | 2026-11-26 |
| Zcash | `zec.rocks:443` | lightwalletd | failed: ; network verified | 2026-11-26 |
| Zcash | `na.zec.rocks:443` | lightwalletd | failed: ; network verified | 2026-11-26 |
| Zcash | `eu.zec.rocks:443` | lightwalletd | failed: ; network verified | 2026-11-26 |
| Zcash Testnet | `testnet.zec.rocks:443` | lightwalletd | failed: ; network verified | 2026-11-26 |
| Litecoin | `tcp://seed-a.litecoin.loshan.co.uk:9333` | litecoin-p2p | failed: ; network verified | 2026-11-26 |
| Litecoin | `tcp://dnsseed.thrasher.io:9333` | litecoin-p2p | failed: ; network verified | 2026-11-26 |
| Litecoin | `tcp://dnsseed.ltcpool.org:9333` | litecoin-p2p | failed: ; network verified | 2026-11-26 |
| Litecoin Testnet | `tcp://dnsseed-testnet.thrasher.io:19335` | litecoin-p2p | failed: ; network verified | 2026-11-26 |
| Bitcoin Gold | `blockbook.btg.zelcore.io` | blockbook | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Dash | `blockbook.dash.zelcore.io` | blockbook | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Dash | `dash.atomicwallet.io` | blockbook | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Qtum | `qtum.atomicwallet.io` | blockbook | all claims pass; network verified | 2026-11-26 |
| Fractal Bitcoin | `mempool.fractalbitcoin.io/api` | esplora | failed: verification; network verified | 2026-11-26 |
| Fractal Bitcoin | `open-api-fractal.unisat.io` | unisat-open-api | ordinals unchecked (no sample address); the other claims pass (2026-11-26); network verified | 2026-12-09 |
| eCash | `chronik.e.cash` | chronik | all claims pass; network verified | 2026-11-26 |
| eCash | `chronik-native1.fabien.cash` | chronik | all claims pass; network verified | 2026-11-26 |
| eCash | `chronik-native2.fabien.cash` | chronik | all claims pass; network verified | 2026-11-26 |
| DigiByte | `digiexplorer.info/api` | esplora | all claims pass; network verified | 2026-11-26 |
| DigiByte | `digibyte.atomicwallet.io` | blockbook | all claims pass; network verified | 2026-11-26 |
| DigiByte | `blockbook.dgb.zelcore.io` | blockbook | all claims pass; network verified | 2026-11-26 |
| TRON | `api.trongrid.io/v1/accounts` | trongrid-v1 | failed: token-discovery, token-history; network answered; its API cannot name its network | 2026-11-26 |
| TRON | `api.trongrid.io` | tron-http | failed: fee; network network: all 3 attempts failed: HTTP 429 | 2026-11-26 |
| TRON | `tron-rpc.publicnode.com` | tron-http | all claims pass; network verified | 2026-11-26 |
| TRON Nile | `nile.trongrid.io/v1/accounts` | trongrid-v1 | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| TRON Nile | `nile.trongrid.io` | tron-http | all claims pass; network verified | 2026-11-26 |
| Solana | `api.mainnet-beta.solana.com` | solana-json-rpc | all claims pass; network verified | 2026-11-26 |
| Solana | `solana-rpc.publicnode.com` | solana-json-rpc | failed: staking; network verified | 2026-11-26 |
| Solana Devnet | `api.devnet.solana.com` | solana-json-rpc | all claims pass; network verified | 2026-11-26 |
| XRP Ledger | `s1.ripple.com:51234` | xrpl-json-rpc | all claims pass; network verified | 2026-11-26 |
| XRP Ledger | `s2.ripple.com:51234` | xrpl-json-rpc | all claims pass; network verified | 2026-11-26 |
| XRP Ledger | `xrplcluster.com` | xrpl-json-rpc | all claims pass; network verified | 2026-11-26 |
| XRP Ledger Testnet | `s.altnet.rippletest.net:51234` | xrpl-json-rpc | all claims pass; network verified | 2026-11-26 |
| XRP Ledger Testnet | `testnet.xrpl-labs.com` | xrpl-json-rpc | all claims pass; network verified | 2026-11-26 |
| Cardano | `api.koios.rest/api/v1` | koios | all claims pass; network verified | 2026-11-26 |
| Cardano | `graph.xray.app/output/services/koios/mainnet/api/v1` | koios | all claims pass; network verified | 2026-11-26 |
| Cardano Preprod | `preprod.koios.rest/api/v1` | koios | all claims pass; network verified | 2026-11-26 |
| Aptos | `api.mainnet.aptoslabs.com/v1` | aptos-rest | all claims pass; network verified | 2026-11-26 |
| Aptos | `mainnet.aptoslabs.com/v1` | aptos-rest | all claims pass; network verified | 2026-11-26 |
| Aptos Testnet | `api.testnet.aptoslabs.com/v1` | aptos-rest | all claims pass; network verified | 2026-11-26 |
| Algorand | `mainnet-api.4160.nodely.dev` | algod | all claims pass; network verified | 2026-11-26 |
| Algorand | `mainnet-api.algonode.cloud` | algod | all claims pass; network verified | 2026-11-26 |
| TON | `toncenter.com/api/v2` | toncenter-v2 | all claims pass; network verified | 2026-11-26 |
| TON | `toncenter.com/api/v3` | toncenter-v3 | failed: token-discovery; network verified | 2026-11-26 |
| TON Testnet | `testnet.toncenter.com/api/v2` | toncenter-v2 | all claims pass; network verified | 2026-11-26 |
| TON Testnet | `testnet.toncenter.com/api/v3` | toncenter-v3 | all claims pass; network verified | 2026-11-26 |
| Sui | `graphql.mainnet.sui.io/graphql` | sui-graphql | all claims pass; network verified | 2026-11-26 |
| Sui | `api.zan.top/public/sui-mainnet/graphql` | sui-graphql | all claims pass; network verified | 2026-11-26 |
| Sui Testnet | `graphql.testnet.sui.io/graphql` | sui-graphql | all claims pass; network verified | 2026-11-26 |
| Sui Testnet | `api.zan.top/public/sui-testnet/graphql` | sui-graphql | failed: balance, token-discovery; network verified | 2026-11-26 |
| NEAR | `rpc.mainnet.near.org` | near-json-rpc | all claims pass; network verified | 2026-11-26 |
| NEAR | `free.rpc.fastnear.com` | near-json-rpc | all claims pass; network verified | 2026-11-26 |
| NEAR | `api.nearblocks.io/v3` | nearblocks | failed: token-discovery; network answered; its API cannot name its network | 2026-11-26 |
| NEAR | `api.fastnear.com` | fastnear | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| NEAR Testnet | `rpc.testnet.near.org` | near-json-rpc | all claims pass; network verified | 2026-11-26 |
| NEAR Testnet | `test.rpc.fastnear.com` | near-json-rpc | all claims pass; network verified | 2026-11-26 |
| NEAR Testnet | `api-testnet.nearblocks.io/v3` | nearblocks | failed: history; network answered; its API cannot name its network | 2026-11-26 |
| Polkadot Asset Hub | `asset-hub-polkadot-rpc.n.dwellir.com` | substrate-json-rpc | all claims pass; network verified | 2026-11-26 |
| Polkadot Asset Hub | `polkadot-asset-hub-rpc.polkadot.io` | substrate-json-rpc | all claims pass; network verified | 2026-11-26 |
| Polkadot Asset Hub | `statemint.api.onfinality.io/public` | substrate-json-rpc | all claims pass; network verified | 2026-11-26 |
| Westend Asset Hub | `westend-asset-hub-rpc.polkadot.io` | substrate-json-rpc | all claims pass; network verified | 2026-11-26 |
| Kusama Asset Hub | `kusama-asset-hub-rpc.polkadot.io` | substrate-json-rpc | all claims pass; network verified | 2026-11-26 |
| Kusama Asset Hub | `asset-hub-kusama-rpc.n.dwellir.com` | substrate-json-rpc | all claims pass; network verified | 2026-11-26 |
| Kusama Asset Hub | `ksm-rpc.stakeworld.io/assethub` | substrate-json-rpc | all claims pass; network verified | 2026-11-26 |
| Astar | `rpc.astar.network` | substrate-json-rpc | all claims pass; network verified | 2026-11-26 |
| Astar | `astar.api.onfinality.io/public` | substrate-json-rpc | all claims pass; network verified | 2026-11-26 |
| Stellar | `horizon.stellar.org` | horizon | all claims pass; network verified | 2026-11-26 |
| Stellar | `horizon.stellar.lobstr.co` | horizon | all claims pass; network verified | 2026-11-26 |
| Stellar Testnet | `horizon-testnet.stellar.org` | horizon | all claims pass; network verified | 2026-11-26 |
| Monero | `xmr-node.cakewallet.com:18081` | monero-daemon-rpc | all claims pass; network verified | 2026-11-26 |
| Monero Stagenet | `stagenet.xmr-tw.org:38081` | monero-daemon-rpc | all claims pass; network verified | 2026-11-26 |
| Monero Stagenet | `node.monerodevs.org:38089` | monero-daemon-rpc | all claims pass; network verified | 2026-11-26 |
| Monero Stagenet | `node2.monerodevs.org:38089` | monero-daemon-rpc | all claims pass; network verified | 2026-11-26 |
| Monero Stagenet | `xmr-lux.boldsuck.org:38081` | monero-daemon-rpc | all claims pass; network verified | 2026-11-26 |
| Internet Computer | `icp-api.io` | icp-replica | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Internet Computer | `rosetta-api.internetcomputer.org` | icp-rosetta | all claims pass; network verified | 2026-11-26 |
| Ethereum | `ethereum-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Ethereum | `1rpc.io/eth` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| Ethereum | `eth.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Ethereum Sepolia | `ethereum-sepolia-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Ethereum Sepolia | `1rpc.io/sepolia` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| Ethereum Hoodi | `ethereum-hoodi-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Ethereum Hoodi | `1rpc.io/hoodi` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| Ethereum Classic | `etc.etcdesktop.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Ethereum Classic | `etc.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Ethereum Classic Mordor | `rpc.mordor.etccooperative.org` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Ethereum Classic Mordor | `geth-mordor.etc-network.info` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Ethereum Classic Mordor | `0xrpc.io/mordor` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Arbitrum One | `arbitrum-one-rpc.publicnode.com` | evm-json-rpc | failed: verification; network verified | 2026-11-26 |
| Arbitrum One | `arb1.arbitrum.io/rpc` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Arbitrum One | `1rpc.io/arb` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| Arbitrum Sepolia | `arbitrum-sepolia-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| OP Mainnet | `mainnet.optimism.io` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| OP Mainnet | `optimism-rpc.publicnode.com` | evm-json-rpc | failed: verification; network verified | 2026-11-26 |
| OP Mainnet | `1rpc.io/op` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| OP Sepolia | `optimism-sepolia-rpc.publicnode.com` | evm-json-rpc | failed: ; network verified | 2026-11-26 |
| BNB Smart Chain | `bsc-dataseed.bnbchain.org` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| BNB Smart Chain | `bsc-dataseed1.binance.org` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| BNB Smart Chain | `bsc-dataseed1.defibit.io` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| BNB Smart Chain | `bsc-dataseed1.ninicoin.io` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| BNB Smart Chain | `bsc-rpc.publicnode.com` | evm-json-rpc | failed: verification; network verified | 2026-11-26 |
| BNB Smart Chain | `1rpc.io/bnb` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| BNB Smart Chain Testnet | `bsc-testnet-rpc.publicnode.com` | evm-json-rpc | failed: fee; network verified | 2026-11-26 |
| Avalanche C-Chain | `api.avax.network/ext/bc/C/rpc` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Avalanche C-Chain | `avalanche-c-chain-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Avalanche C-Chain | `1rpc.io/avax/c` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| Avalanche Fuji C-Chain | `avalanche-fuji-c-chain-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| HyperEVM | `rpc.hyperliquid.xyz/evm` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| HyperEVM | `hyperliquid-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| HyperEVM | `1rpc.io/hyperliquid` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| HyperEVM Testnet | `rpc.hyperliquid-testnet.xyz/evm` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| HyperEVM Testnet | `hyperliquid-testnet.drpc.org` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Base | `base-rpc.publicnode.com` | evm-json-rpc | failed: verification; network verified | 2026-11-26 |
| Base | `mainnet.base.org` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Base | `1rpc.io/base` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| Base Sepolia | `base-sepolia-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Linea | `linea-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Linea | `rpc.linea.build` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Linea | `1rpc.io/linea` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| Scroll | `scroll-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Scroll | `rpc.scroll.io` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Scroll | `1rpc.io/scroll` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| Mantle | `mantle-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Mantle | `rpc.mantle.xyz` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Polygon PoS | `polygon-bor-rpc.publicnode.com` | evm-json-rpc | failed: verification; network verified | 2026-11-26 |
| Polygon PoS | `1rpc.io/matic` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| Polygon PoS Amoy | `polygon-amoy-bor-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Linea Sepolia | `linea-sepolia-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Celo Sepolia | `forno.celo-sepolia.celo-testnet.org` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Cronos EVM Testnet | `evm-t3.cronos.org` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| ZKsync Era Sepolia | `sepolia.era.zksync.dev` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Sonic Testnet | `rpc.testnet.soniclabs.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Ink Sepolia | `rpc-gel-sepolia.inkonchain.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Ink Sepolia | `ink-sepolia-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| X Layer Testnet | `testrpc.xlayer.tech/terigon` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| X Layer Testnet | `xlayertestrpc.okx.com/terigon` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| 0G Galileo | `evmrpc-testnet.0g.ai` | evm-json-rpc | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| 0G Galileo | `0g-galileo-testnet.drpc.org` | evm-json-rpc | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| 0G Galileo | `16602.rpc.thirdweb.com` | evm-json-rpc | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| Decred | `dcrdata.decred.org/insight/api` | insight | failed: utxo; network answered; its API cannot name its network | 2026-11-26 |
| Kaspa | `api.kaspa.org` | kaspa-rest | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Kaspa Testnet 10 | `api-tn10.kaspa.org` | kaspa-rest | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| VeChainThor | `mainnet.vechain.org` | thor-rest | all claims pass; network verified | 2026-11-26 |
| VeChainThor | `mainnet.vecha.in` | thor-rest | all claims pass; network verified | 2026-11-26 |
| VeChainThor | `mainnetc1.vechain.network` | thor-rest | all claims pass; network verified | 2026-11-26 |
| VeChainThor | `mainnetc2.vechain.network` | thor-rest | all claims pass; network verified | 2026-11-26 |
| VeChainThor | `node-mainnet.vechain.energy` | thor-rest | all claims pass; network verified | 2026-11-26 |
| Sei | `evm-rpc.sei-apis.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Sei | `sei-evm-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Celo | `forno.celo.org` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Celo | `celo-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Celo | `1rpc.io/celo` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| Cronos EVM | `evm.cronos.org` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Cronos EVM | `cronos-evm-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Cronos EVM | `1rpc.io/cro` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| opBNB | `opbnb-mainnet-rpc.bnbchain.org` | evm-json-rpc | failed: fee; network verified | 2026-11-26 |
| opBNB | `opbnb-rpc.publicnode.com` | evm-json-rpc | failed: fee; network verified | 2026-11-26 |
| opBNB | `1rpc.io/opbnb` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| ZKsync Era | `mainnet.era.zksync.io` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| ZKsync Era | `1rpc.io/zksync2-era` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| Sonic | `rpc.soniclabs.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Sonic | `sonic-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Sonic | `1rpc.io/sonic` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| Berachain | `rpc.berachain.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Berachain | `berachain-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Unichain | `mainnet.unichain.org` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Unichain | `unichain-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Unichain | `1rpc.io/unichain` | evm-json-rpc | failed: balance, fee, broadcast, token-balance, verification; network network: evm-json-rpc rpc error: {"code" | 2026-11-26 |
| Ink | `rpc-gel.inkonchain.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Ink | `ink-rpc.publicnode.com` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| X Layer | `rpc.xlayer.tech` | evm-json-rpc | all claims pass; network verified | 2026-11-26 |
| Bittensor | `entrypoint-finney.opentensor.ai` | substrate-json-rpc | all claims pass; network verified | 2026-11-26 |
| OP Mainnet | `explorer.optimism.io` | blockscout | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Scroll | `scroll.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Celo | `celo.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| ZKsync Era | `zksync.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Unichain | `unichain.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Ink | `explorer.inkonchain.com` | blockscout | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Avalanche C-Chain | `api.routescan.io/v2/network/mainnet/evm/43114/etherscan` | blockscout | all claims pass; network answered; its API cannot name its network; `getLogs` answers 100 rows without an `offset` (notes.md 2026-12-03) | 2026-12-03 |
| Mantle | `api.routescan.io/v2/network/mainnet/evm/5000/etherscan` | blockscout | all claims pass; network answered; its API cannot name its network; `getLogs` answers 100 rows without an `offset` (notes.md 2026-12-03) | 2026-12-03 |
| Ethereum Sepolia | `eth-sepolia.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Ethereum Hoodi | `eth-hoodi.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Ethereum Classic Mordor | `etc-mordor.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| OP Sepolia | `testnet-explorer.optimism.io` | blockscout | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Base Sepolia | `base-sepolia.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Avalanche Fuji C-Chain | `api.routescan.io/v2/network/testnet/evm/43113/etherscan` | blockscout | all claims pass; network answered; its API cannot name its network; `getLogs` answers 100 rows without an `offset` (notes.md 2026-12-03) | 2026-12-03 |
| Celo Sepolia | `celo-sepolia.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| ZKsync Era Sepolia | `zksync-sepolia.blockscout.com` | blockscout | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Ink Sepolia | `explorer-sepolia.inkonchain.com` | blockscout | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Aptos | `api.mainnet.aptoslabs.com/v1/graphql` | aptos-indexer | all claims pass; network verified | 2026-11-26 |
| Aptos Testnet | `api.testnet.aptoslabs.com/v1/graphql` | aptos-indexer | all claims pass; network verified | 2026-11-26 |
| Algorand | `mainnet-idx.4160.nodely.dev` | algorand-indexer | all claims pass; network verified | 2026-11-26 |
| Algorand | `mainnet-idx.algonode.cloud` | algorand-indexer | all claims pass; network verified | 2026-11-26 |
| Cosmos Hub | `cosmos-rest.publicnode.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Cosmos Hub | `cosmos-api.polkachu.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Celestia | `celestia-api.polkachu.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Celestia | `public-celestia-lcd.numia.xyz` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| dYdX Chain | `dydx-rest.publicnode.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| dYdX Chain | `dydx-api.polkachu.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| dYdX Chain | `dydx-rest.kingnodes.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Terra | `terra-rest.publicnode.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Terra | `terra-api.polkachu.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Kava | `api.data.kava.io` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Kava | `kava-rest.publicnode.com` | cosmos-rest | failed: history; network verified | 2026-11-26 |
| Kava | `kava-api.polkachu.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Injective | `injective-rest.publicnode.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Injective | `injective-api.polkachu.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Injective | `sentry.lcd.injective.network` | cosmos-rest | failed: history, fee; network verified | 2026-11-26 |
| Akash | `akash-rest.publicnode.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Akash | `akash-api.polkachu.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Akash | `api.akashnet.net` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Akash | `rest-akash.ecostake.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Babylon Genesis | `babylon-rest.publicnode.com` | cosmos-rest | failed: fee; network verified | 2026-11-26 |
| Babylon Genesis | `api.babylon.validatus.com` | cosmos-rest | failed: fee; network verified | 2026-11-26 |
| Osmosis | `lcd.osmosis.zone` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Osmosis | `osmosis-rest.publicnode.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Osmosis | `osmosis-api.polkachu.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Dymension | `dymension-api.polkachu.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Dymension | `api.dymension.nodestake.org` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Dymension | `dymension-mainnet-api.crouton.digital` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Saga | `saga-rest.publicnode.com` | cosmos-rest | failed: history; network verified | 2026-11-26 |
| Saga | `saga-api.polkachu.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Saga | `api.saga.nodestake.org` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Allora | `allora-api.polkachu.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| Allora | `allora-api.mainnet.allora.network` | cosmos-rest | failed: history; network verified | 2026-11-26 |
| BandChain | `band-api.polkachu.com` | cosmos-rest | all claims pass; network verified | 2026-11-26 |
| BandChain | `laozi1.bandchain.org/api` | cosmos-rest | failed: history; network verified | 2026-11-26 |
| Cosmos Hub Testnet | `rest.provider-sentry-01.hub-testnet.polypore.xyz` | cosmos-rest | network, balance and send build through the CLI (services.json) | 2026-11-30 |
| Cosmos Hub Testnet | `rest.provider-sentry-02.hub-testnet.polypore.xyz` | cosmos-rest | network, balance and send build through the CLI (services.json) | 2026-11-30 |
| Cosmos Hub Testnet | `cosmos-testnet-api.polkachu.com` | cosmos-rest | network, balance and send build through the CLI (services.json) | 2026-11-30 |
| Cosmos Hub Testnet | `cosmos-testnet-api.itrocket.net` | cosmos-rest | network, balance and send build through the CLI (services.json) | 2026-11-30 |
| Cosmos Hub Testnet | `cosmos.api.testnet.cumulo.me` | cosmos-rest | network, balance and send build through the CLI (services.json) | 2026-11-30 |
| Osmosis Testnet | `lcd.osmotest5.osmosis.zone` | cosmos-rest | network, balance and send build through the CLI (services.json) | 2026-11-30 |
| Osmosis Testnet | `lcd.testnet.osmosis.zone` | cosmos-rest | network, balance and send build through the CLI (services.json) | 2026-11-30 |
| Injective Testnet | `testnet.sentry.lcd.injective.network` | cosmos-rest | network, balance and send build through the CLI (services.json) | 2026-11-30 |
| Injective Testnet | `k8s.testnet.lcd.injective.network` | cosmos-rest | network, balance and send build through the CLI (services.json) | 2026-11-30 |
| Injective Testnet | `injective-testnet-rest.publicnode.com` | cosmos-rest | network, balance and send build through the CLI (services.json) | 2026-11-30 |
| Injective Testnet | `injective-testnet-api.polkachu.com` | cosmos-rest | network, balance and send build through the CLI (services.json) | 2026-11-30 |
| Peercoin | `blockbook.peercoin.net` | blockbook | all claims pass; network verified | 2026-11-26 |
| Peercoin Testnet | `tblockbook.peercoin.net` | blockbook | all claims pass; network verified | 2026-11-26 |
| Filecoin | `api.node.glif.io/rpc/v1` | lotus-json-rpc | all claims pass; network verified | 2026-11-26 |
| Filecoin | `filfox.info/rpc/v1` | lotus-json-rpc | all claims pass; network verified | 2026-11-26 |
| Filecoin | `filecoin.drpc.org` | lotus-json-rpc | all claims pass; network verified | 2026-11-26 |
| Filecoin | `filfox.info/api/v1` | filfox | all claims pass; network answered; its API cannot name its network | 2026-11-26 |
| Algorand TestNet | `testnet-api.4160.nodely.dev` | algod | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| Algorand TestNet | `testnet-api.algonode.cloud` | algod | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| Algorand TestNet | `testnet-idx.4160.nodely.dev` | algorand-indexer | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| Algorand TestNet | `testnet-idx.algonode.cloud` | algorand-indexer | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| Hedera Testnet | `testnet.mirrornode.hedera.com` | hedera-mirror | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| Hedera Testnet | `testnet.mirrornode.hedera.com/api/v1/network/nodes` | hedera-hapi | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| Starknet Sepolia | `starknet-sepolia-rpc.publicnode.com` | starknet-json-rpc | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| Starknet Sepolia | `api.zan.top/public/starknet-sepolia` | starknet-json-rpc | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| Starknet Sepolia | `starknet-sepolia.drpc.org` | starknet-json-rpc | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| Filecoin Calibration | `api.calibration.node.glif.io/rpc/v1` | lotus-json-rpc | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| Filecoin Calibration | `calibration.filfox.info/rpc/v1` | lotus-json-rpc | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| Filecoin Calibration | `filecoin-calibration.drpc.org` | lotus-json-rpc | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| Filecoin Calibration | `calibration.filfox.info/api/v1` | filfox | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| VeChainThor Testnet | `testnet.vechain.org` | thor-rest | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
| VeChainThor Testnet | `testnetc1.vechain.network` | thor-rest | network check and reads with its network (../networks/notes.md) | 2026-11-30 |
