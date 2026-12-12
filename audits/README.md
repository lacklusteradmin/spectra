# Audits

What was checked against official sources and live networks, by aspect. Each
folder holds the newest information for its aspect: a `README.md` table with
one row per item, its source and the date it was last checked, and the data
behind it. A check is read-only: nothing is signed, funded or broadcast.

| Folder | One row per |
|---|---|
| [tokens/](tokens/README.md) | Token contract deployment: its issuer's or bridge's source, on-chain reads, candidates left out |
| [icons/](icons/README.md) | Coin and chain icon: its official artwork, the comparison with the official mark, layout; tokens that draw the letter mark |
| [networks/](networks/README.md) | Network: chain identity, keys, fee rules, protocol parameters and upgrades |
| [endpoints/](endpoints/README.md) | Built-in endpoint: its network and each capability it claims |
| [explorers/](explorers/README.md) | Built-in explorer: its address page |
| [faucets/](faucets/README.md) | Test network: its faucet |
| [staking/](staking/README.md) | Staking network: the protocol evidence behind its flow |
| [security/](security/README.md) | Area of core read for fund safety: what its code was read against, what was found correct, each finding and where it stands |

File names carry no dates; each row and each entry says when it was checked.
A new check updates the row and adds its findings to the folder's files,
newest first, keeping what earlier checks found.
