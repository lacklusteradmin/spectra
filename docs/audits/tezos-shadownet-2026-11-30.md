# Tezos Shadownet, 2026-11-30

Read-only checks behind `Chain::TezosShadownet` (`tezos-shadownet`) and its
`tezos-rpc` and `tzkt` endpoints. Nothing was injected; simulations and
`/helpers/forge/operations` only. Mainnet's facts are in
[tezos-2026-11-24](tezos-2026-11-24.md).

## Which network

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

## Protocol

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

## Endpoints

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

## Faucet and explorer

- `https://faucet.shadownet.teztnets.com/`: JS-rendered; its `config.json`
  names it "Tezos Shadownet Faucet", network "Shadownet"; reCAPTCHA and
  proof-of-work, no login.
- TzKT: `https://shadownet.tzkt.io/{hash}` and `/{address}` answered 200,
  their titles naming the operation and the account.
