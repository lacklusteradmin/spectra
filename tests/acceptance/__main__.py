"""Drives the real `spectra` binary end to end against throwaway data
directories: `python3 -B tests/acceptance [path/to/spectra]`.

Rules are tested in core with `cargo test`. This covers what only the built
binary shows: state that crosses a process boundary, what lands on disk (the
SQLite store and the file secret store), the exit-code contract, the CLI's own
confirmation gates, the staged sends and staking that the suites beside this
file drive through loopback nodes, and the network guard.

No external network. Core enforces this: `SPECTRA_LOOPBACK_ONLY` refuses and
journals every request to a non-loopback host, and any journaled request
fails the run.
"""
import json
import os
import pathlib
import shutil
import sqlite3
import subprocess
import sys
import tempfile

from harness import LEGAL, ROOT

HERE = pathlib.Path(__file__).resolve().parent

# Exit codes are part of the interface: 0 done, 1 failed, 2 the caller asked
# wrongly, 3 core considered it and said no.
OK, FAILED, USAGE, REJECTED = 0, 1, 2, 3

# Each suite owns its data directories and its loopback nodes, so they all run
# at once, beside the checks below, and the slowest sets the pace instead of
# their sum.
SUITES = {
    'send_stages': 'staged EVM sends across processes',
    'send_polkadot': 'Polkadot Asset Hub staged sends, finalized outcomes and a USDT asset transfer',
    'send_cardano': 'a Cardano account spent across its addresses with a CIP-20 memo, broadcast once as signed',
    'cip113': 'Cardano CIP-113 tokens listed, in history, terms read, send refused and restored',
    'send_bitcoin': 'a Bitcoin send choosing its coin, paying two recipients and a memo, then replaced at a higher rate',
    'multisig_psbt': 'a 2-of-3 Bitcoin PSBT across three data directories',
    'multisig_safe': 'Safe owners sign, join and execute a Safe transaction',
    'multisig_tron': 'Tron active-permission spends signed in two data directories',
    'multisig_xrp': 'XRP signer-list payments signed across data directories',
    'multisig_stellar': 'Stellar payments signed across data directories',
    'multisig_aptos': 'Aptos MultiKey transfers signed across data directories',
    'multisig_cardano': 'Cardano native scripts witnessed by CIP-1854 keys',
    'multisig_substrate': 'Asset Hub pallet-multisig approvals execute a transfer',
    'multisig_ton': 'TON multisig v2 orders proposed and approved by signers',
    'wallet_operations': 'wallet operations: closing accounts, deleting keys',
    'issued_assets': 'XRP Ledger and Stellar trust lines opened, paid and removed',
    'nfts': 'ERC-721 and ERC-1155 transfers broadcast as signed',
    'nfts_cardano': 'Cardano CIP-25 and CIP-68 NFTs listed apart from tokens, one sent and broadcast once as signed',
    'dapp_cardano': 'a Cardano wallet connected to a dapp, its transaction reviewed, signed and submitted across processes',
    'dapp_bitcoin': 'a Bitcoin wallet connected to a dapp, its PSBT reviewed, signed and broadcast across processes',
    'zcash_shielded': 'Zcash shielded scanning, transfers, TEX payments, a viewing-key watch and recovery',
    'litecoin_mweb': 'Litecoin MWEB scanning, peg-ins, peg-outs and recovery',
    'trc10': 'TRC-10 staged send, broadcast and confirmation',
    'staking': 'staking signed, retried and recovered across processes',
    'icp_staking': 'ICP neuron staking reopened and refused on a forged certificate',
    'staking_cardano': 'a Cardano stake key registered, its vote delegated and its rewards claimed across processes',
    'staking_babylon': 'a Bitcoin stake registered on Babylon Genesis, found again from history, unbonded and withdrawn',
    'send_near': 'NEAR durable retries and final status recovery',
    'send_cosmos': 'a Cosmos Hub memo send rejected, retried as signed and confirmed',
    'send': 'a password-protected owned send',
    'send_tokens': 'a TON jetton send with a comment, resolved from its trace across processes',
    'send_icp_zcash': 'ICP and transparent Zcash sends with an identical retry; a Zcash send from a chosen coin to two recipients',
    'endpoints': 'the endpoint listing and health verdict',
}


class Run:
    """Counts what passed and failed, and prints each check as it lands."""

    def __init__(self, binary, data):
        self.binary = binary
        self.data = data
        self.passed = 0
        self.failed = 0

    @staticmethod
    def section(title):
        print(f'\n\033[1m{title}\033[0m')

    def verdict(self, description, ok, detail=''):
        if ok:
            self.passed += 1
            print(f'  \033[32m✓\033[0m {description}')
        else:
            self.failed += 1
            print(f'  \033[31m✗\033[0m {description}')
            if detail:
                print('    ' + detail.strip().replace('\n', '\n    '))

    def spectra(self, *args, data=None, **env):
        """Run the binary against `data` (the shared directory unless named);
        its exit status and its stdout and stderr together."""
        result = subprocess.run(
            [str(self.binary), '--data-dir', str(data or self.data), *args],
            capture_output=True, text=True, timeout=120, env={**os.environ, **env})
        return result.returncode, result.stdout + result.stderr

    def check(self, description, expected, *args, contains=None, data=None, **env):
        """The command exits `expected`, and says `contains` when given."""
        status, output = self.spectra(*args, data=data, **env)
        ok = status == expected and (contains is None or contains in output)
        wanted = f'exit {expected}' + (f' saying {contains!r}' if contains else '')
        self.verdict(description, ok, f'exit {status}, wanted {wanted}\n{output}')
        return output

    def holds(self, description, ok, detail=''):
        self.verdict(description, ok, detail)


def build():
    """The CLI, and the fixture programs the Zcash and MWEB suites run beside it."""
    # All targets, so these resolve the features `cargo test` does and reuse its
    # dependencies: a dev-dependency's features would otherwise split off a
    # second build of hyper, regex and everything above them, core included.
    subprocess.run(['cargo', 'build', '--quiet', '--all-targets'], cwd=ROOT, check=True)
    return ROOT / 'target/debug/spectra'


# Run by hand only: a real daemon, and the driver's own helpers.
NOT_SUITES = {'monero_regtest', 'harness', '__main__'}


def start_suites(binary, logs):
    """Every suite, started at once; each writes its output to its own log."""
    present = {path.stem for path in HERE.glob('*.py')} - NOT_SUITES
    assert present == set(SUITES), f'suites not listed or listed but missing: {present ^ set(SUITES)}'
    running = {}
    for name in SUITES:
        log = open(logs / f'{name}.log', 'w')
        running[name] = (subprocess.Popen(
            [sys.executable, '-B', str(HERE / f'{name}.py'), str(binary)],
            stdout=log, stderr=subprocess.STDOUT), log)
    return running


def wallet_id(run, name):
    status, output = run.spectra('--json', 'wallet', 'show', name)
    assert status == OK, output
    return json.loads(output)['wallet']['id']


def checks(run):
    run.section('exit codes')
    run.check('a valid request succeeds', OK,
              'address', 'validate', '--chain', 'Bitcoin', 'bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4')
    run.check('an unknown wallet is refused', REJECTED, 'wallet', 'show', 'no such wallet')
    run.check('an unknown option value is a usage error', USAGE, 'chains', '--tag', 'sidechain')
    run.check('a ticker is not a network name', USAGE, 'token', 'catalog', '--chain', 'ETH')
    run.check('a refusal by core is rejected', REJECTED, 'address', 'validate', '--chain', 'Ethereum', '0xnothex')
    run.check('every command reports in text', OK, 'wallet', 'list', contains='no wallets yet')

    run.section('wallets across processes')
    run.check('imports a known mnemonic', OK,
              'wallet', 'import', '--chain', 'Solana', '--name', 'Acceptance SOL', SPECTRA_SEED=LEGAL)
    run.check('a new process reads back its derived address', OK,
              '--json', 'wallet', 'show', 'Acceptance SOL', contains='BLeUXTx9thHGT7VJUtF9vHEmfMDgW1nnKZ9UVer2CoLX')
    run.check('an asset the wallet does not hold cannot be hidden', REJECTED,
              'wallet', 'hide', 'Acceptance SOL', 'ethereum:erc-20:0x6b175474e89094c44da98b954eedeac495271d0f')
    run.check('creates a wallet', OK, 'wallet', 'new', '--chain', 'Bitcoin', '--name', 'Acceptance BTC')

    # A store a build cannot read is refused, never rewritten, until the user
    # discards it. Discarding runs on a copy: the store and secrets are still
    # needed below.
    run.section('an unreadable store')
    with tempfile.TemporaryDirectory() as copy:
        shutil.copytree(run.data, copy, dirs_exist_ok=True)
        fresh = '"derivationFlags":{"passphrase":false,"hmacKey":false,"uniformExpansion":false}'
        stale = '"derivationFlags":{"passphrase":false,"mnemonicWordlist":null,"hmacKey":false,"uniformExpansion":false}'
        with sqlite3.connect(pathlib.Path(copy) / 'spectra.sqlite') as store:
            store.execute('UPDATE wallets SET payload = REPLACE(payload, ?, ?)', (fresh, stale))
        run.check('an unreadable store names the way out', FAILED,
                  'wallet', 'list', data=copy, contains='settings discard --yes')
        run.check('discarding it asks for --yes', USAGE, 'settings', 'discard', data=copy)
        run.check('discards it', OK, 'settings', 'discard', '--yes', data=copy)
        run.check('and starts an empty store', OK, 'wallet', 'list', data=copy, contains='no wallets yet')

    run.section('sealed secrets')
    run.check('export returns the phrase it sealed', OK,
              '--json', 'wallet', 'export', 'Acceptance SOL', '--yes', contains=f'"seedPhrase":"{LEGAL}"')
    run.check('a wrong password cannot unseal it', REJECTED,
              'wallet', 'export', 'Acceptance SOL', '--yes', SPECTRA_PASSWORD='wrong')
    run.check('a key export asks for --yes', USAGE, 'wallet', 'export', 'Acceptance SOL', '--key', 'private-key')
    run.check('imports without a password', OK,
              'wallet', 'import', '--chain', 'Solana', '--account', '1', '--name', 'Open SOL', '--no-password',
              SPECTRA_SEED=LEGAL)
    # No password is no plaintext: core seals the phrase under its device key,
    # so neither the words nor their base64 are in the seed bucket.
    secrets = run.data / 'secrets'
    sealed = [path.read_bytes() for path in (secrets / 'seed').iterdir()]
    run.holds('every phrase is stored sealed',
              any((secrets / 'device_key').iterdir())
              and not any(b'legal winner' in raw or b'bGVnYWwgd2lubmVy' in raw for raw in sealed))
    run.check('a whitespace-only password is refused', REJECTED,
              'wallet', 'import', '--chain', 'Solana', '--name', 'Blank SOL',
              SPECTRA_PASSWORD='   ', SPECTRA_SEED=LEGAL)
    run.check('and so is one shorter than four characters', REJECTED,
              'wallet', 'import', '--chain', 'Solana', '--name', 'Short SOL',
              SPECTRA_PASSWORD='abc', SPECTRA_SEED=LEGAL)
    run.check('and so is an empty password file', REJECTED,
              'wallet', 'new', '--chain', 'Solana', '--name', 'Blank SOL', '--password-file', '/dev/null')

    run.section('private-key wallets')
    key_file = run.data / 'pk.hex'
    key_file.write_text('4c0883a69102937d6231471b5dbb6204fe5129617082792ae468d01a3f362318\n')
    run.check('imports a key from a file', OK,
              'wallet', 'import', '--chain', 'Ethereum', '--name', 'PK Wallet', '--private-key-file', str(key_file),
              SPECTRA_PASSWORD='correct horse')

    # monero-wallet-rpc's wallet B, from the proof vectors: watched by its
    # view key, then given its spend key, which upgrades it in place and
    # exports back with the view key derived from it. A key wallet2 would
    # reduce first is refused, and a phrase is created in either Monero
    # format. Proofs and key images read the chain or a synced wallet, so
    # only their refusals run here; tests/acceptance/monero_regtest.py runs
    # them.
    run.section('monero keys and proofs')
    vectors = json.loads((ROOT / 'core/tests/fixtures/monero-proofs.json').read_text())
    official = vectors['b']
    run.check('watches a wallet by its view key', OK,
              'wallet', 'watch', '--chain', 'Monero', '--name', 'Watch B', '--address', official['address'],
              '--view-key', official['private_view_key'])
    run.check('its spend key upgrades it', OK,
              'wallet', 'import', '--chain', 'Monero', '--name', 'Spend B', '--private-key-env', 'SPECTRA_KEY',
              SPECTRA_KEY=official['private_spend_key'], contains='Watch B')
    run.check('a new process reads it back able to sign', OK,
              '--json', 'wallet', 'show', 'Watch B', contains='"isWatchOnly":false')
    run.check('its export is the spend key', OK,
              '--json', 'wallet', 'export', 'Watch B', '--yes', contains=f'"spendKey":"{official["private_spend_key"]}"')
    run.check('and the view key derived from it', OK,
              '--json', 'wallet', 'export', 'Watch B', '--key', 'view-key', '--yes',
              contains=f'"viewKey":"{official["private_view_key"]}"')
    run.check('a spend key at the group order is refused', REJECTED,
              'wallet', 'import', '--chain', 'Monero', '--name', 'Order XMR', '--private-key-env', 'SPECTRA_KEY',
              SPECTRA_KEY='edd3f55c1a631258d69cf7a2def9de1400000000000000000000000000000010')
    status, output = run.spectra('--json', 'wallet', 'new', '--chain', 'Monero', '--name', 'Polyseed XMR',
                                 '--words', '16', '--no-password')
    run.holds('creates a 16-word Polyseed', status == OK and len(json.loads(output)['seedPhrase'].split()) == 16,
              output)
    run.check('and no length Monero does not create', USAGE,
              'wallet', 'new', '--chain', 'Monero', '--name', 'Short XMR', '--words', '12', '--no-password')
    images = run.data / 'b.key-images'
    images.write_bytes(bytes.fromhex(vectors['key_images']['file']))
    run.check('a wallet with its spend key imports no key images', REJECTED,
              'wallet', 'import-key-images', 'Watch B', '--file', str(images))
    other = json.loads((ROOT / 'core/tests/fixtures/monero-subaddresses.json').read_text())['networks'][0]
    run.check('watches another wallet', OK,
              'wallet', 'watch', '--chain', 'Monero', '--name', 'Watch XMR', '--address', other['primary'],
              '--view-key', other['private_view_key'])
    run.check('which refuses another wallet\'s key images', REJECTED,
              'wallet', 'import-key-images', 'Watch XMR', '--file', str(images))
    run.check('and a file that is not key images', REJECTED,
              'wallet', 'import-key-images', 'Watch XMR', '--file', '/dev/null')
    run.check('a view-only wallet makes no spend proof', REJECTED,
              'wallet', 'prove-spend', 'Watch XMR', '--txid', '00' * 32)
    run.check('nor a payment proof to another address', REJECTED,
              'wallet', 'prove-transaction', 'Watch XMR', '--txid', '00' * 32, '--address', official['address'])
    run.check('a proof is checked only on Monero', USAGE,
              'wallet', 'check-spend-proof', '--chain', 'Bitcoin', '--txid', '00' * 32, '--signature', 'SpendProofV1')
    run.check('an account to prove needs an amount', USAGE,
              'wallet', 'prove-reserve', 'Watch B', '--account', '0')

    # Commands that disclose a secret, move funds or destroy state need --yes.
    run.section('confirmation gates')
    run.check('export will not print a seed without --yes', USAGE, 'wallet', 'export', 'Acceptance BTC')
    run.check('delete will not run without --yes', USAGE, 'wallet', 'delete', 'Acceptance BTC')
    run.check('reset will not run without --yes', USAGE, 'settings', 'reset')

    # Checked on disk rather than through `export`, which stops at "no such
    # wallet" before it reaches the secret store: a wallet row can go while
    # its sealed material stays behind, and that is the leak worth asserting
    # against. The file store percent-encodes `.`, so the key `<id>.seed` is
    # `seed/<id>%2Eseed`. Each file must exist before deletion, or its absence
    # afterwards proves nothing about where the check looked.
    run.section('deletion')
    seed_file = secrets / 'seed' / f'{wallet_id(run, "Acceptance BTC")}%2Eseed'
    key_secret = secrets / 'private_key' / f'{wallet_id(run, "PK Wallet")}%2Eprivatekey'
    run.holds('the sealed seed is on disk', seed_file.is_file())
    run.holds('the sealed key is on disk', key_secret.is_file())
    run.check('deletes the seed wallet', OK, 'wallet', 'delete', 'Acceptance BTC', '--yes')
    run.check('deletes the key wallet', OK, 'wallet', 'delete', 'PK Wallet', '--yes')
    run.check('the deleted wallet is gone', REJECTED, 'wallet', 'show', 'Acceptance BTC')
    run.holds('its sealed seed went with it', not seed_file.exists())
    run.holds('its sealed key went with it', not key_secret.exists())


def main():
    binary = pathlib.Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else build()
    with tempfile.TemporaryDirectory() as scratch:
        scratch = pathlib.Path(scratch)
        data, logs = scratch / 'data', scratch / 'logs'
        data.mkdir()
        logs.mkdir()
        # The harness confined this process to loopback when it loaded; every
        # process started here, the suites' included, inherits the journal.
        journal = pathlib.Path(os.environ['SPECTRA_LOOPBACK_ONLY'])
        canary = scratch / 'canary.journal'
        # Wallets created here are throwaway, so the password is too.
        os.environ['SPECTRA_PASSWORD'] = 'acceptance-password'

        running = start_suites(binary, logs)
        run = Run(binary, data)
        checks(run)

        run.section('loopback suites')
        for name, (process, log) in running.items():
            status = process.wait()
            log.close()
            run.verdict(SUITES[name], status == 0, (logs / f'{name}.log').read_text())

        run.section('no external network')
        # The guard must catch a real attempt, or an empty journal proves
        # nothing. Health probes call every built-in provider directly, so
        # this one is refused.
        run.check('a probe of remote providers reports them unreachable', FAILED,
                  '--json', 'endpoints', 'probe', '--chain', 'bitcoin', SPECTRA_LOOPBACK_ONLY=str(canary))
        refused = canary.read_text() if canary.exists() else ''
        run.holds('and the refusal is journaled by host', 'https://blockstream.info/' in refused, refused)
        # A directory is no journal: a refusal heard by nobody fails the command.
        run.check('a refusal that cannot be journaled fails the command', 70,
                  '--json', 'endpoints', 'probe', '--chain', 'bitcoin', SPECTRA_LOOPBACK_ONLY=str(scratch))
        reached = journal.read_text()
        run.holds('no command reached beyond loopback', not reached, f'refused, then journaled:\n{reached}')

    print()
    if run.failed:
        print(f'\033[31m{run.failed} failed\033[0m, {run.passed} passed')
        sys.exit(1)
    print(f'\033[32m{run.passed} passed\033[0m')


main()
