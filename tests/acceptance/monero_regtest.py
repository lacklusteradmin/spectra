#!/usr/bin/env python3
"""Real-node integration, entirely offline: --monerod /path/to/verified/monerod.

Separate from make test-cli because the official daemon is an optional test tool.
Production has no fakechain bypass; only this loopback proxy normalizes nettype.

After a send the official daemon accepts, the wallet pays its fresh receive
subaddress and four more in one block — 0/199 and 0/300, 49/199 and 50/0,
each second one inside wallet2's lookahead only once the first is found. The
phrase restored in another directory finds every one and rotates past them;
the view key alone, in a third, finds what was received without seeing what
was spent and refuses to send; the key images monero-wallet-cli exports from
the same seed show it what was spent, and the phrase upgrades it in place.
The official wallet's spend key, imported in a fourth, restores the same
wallet and signs.

A second wallet, funded in two accounts by one transaction it sees pending in
the pool and then mined, pays two recipients from its richest account at the
fastest priority, then sends that account whole. The official wallet RPC from
the same archive, restored from that wallet's seed, checks each from the
chain: which account paid, where the change went, what is left, and every
payment proof with `check_tx_key`. Each proof Spectra makes the official
wallet checks, and each the official wallet makes Spectra checks: payment
proofs (`OutProof` from the payer, `InProof` from a recipient), the spend
proof of the payer's send, and reserve proofs of all it holds and of one
account's amount.
"""
import argparse
import contextlib
import json
import pathlib
import socket
import subprocess
import time
import urllib.request

from harness import ARGS, Handler, Spectra, fixture, scratch, serve

# The Monero seed of the wallet the recorded fixtures were made with: Monero
# reads its own 25-word seed, not BIP-39.
MONERO_SEED = ('syndrome portents apex vivid flippant dizzy bumper duplex enjoy deodorant bunch pigment wolf muppet tuition wept ailments kiwi roles against today morsel eternal excess wolf')
# A scan or a decoy selection against the daemon outlasts the harness's default.
SCAN = 180
PICONEROS = 10 ** 12


def piconeros(amount):
    """An exact decimal of XMR in piconeros."""
    whole, _, fraction = amount.partition('.')
    return int(whole) * PICONEROS + int(fraction.ljust(12, '0') or 0)


def rpc(daemon, method, params=None):
    request = {'jsonrpc': '2.0', 'id': '0', 'method': method, 'params': params or {}}
    return json.load(urllib.request.urlopen(daemon + '/json_rpc', json.dumps(request).encode(), timeout=120))['result']


@contextlib.contextmanager
def regtest(monerod, directory):
    """The official daemon on an offline regtest chain, for the block's
    length: its RPC URL."""
    with socket.socket() as port:
        port.bind(('127.0.0.1', 0))
        rpc_port = port.getsockname()[1]
    daemon = f'http://127.0.0.1:{rpc_port}'
    with open(directory / 'daemon.log', 'w') as log:
        process = subprocess.Popen([monerod, '--regtest', '--offline', '--fixed-difficulty', '1',
            '--no-igd', '--no-zmq', '--p2p-bind-port', '0', '--hide-my-port', '--non-interactive', '--disable-dns-checkpoints',
            '--check-updates', 'disabled', '--rpc-bind-ip', '127.0.0.1',
            '--rpc-bind-port', str(rpc_port), '--data-dir', str(directory / 'node')], stdout=log, stderr=log)
        try:
            for _ in range(100):
                try:
                    info = rpc(daemon, 'get_info')
                    assert info['nettype'] == 'fakechain' and info['offline']
                    break
                except (OSError, KeyError):
                    assert process.poll() is None, (directory / 'daemon.log').read_text()
                    time.sleep(.1)
            else:
                raise AssertionError('monerod did not start')
            yield daemon
        finally:
            process.terminate()
            try: process.wait(timeout=15)
            except subprocess.TimeoutExpired:
                process.kill(); process.wait()


@contextlib.contextmanager
def official_wallet(monerod, directory, daemon):
    """The official wallet RPC shipped beside `monerod`, against the daemon,
    for the block's length: a function that calls one of its methods. It
    reads the chain with mainnet rules, which a regtest chain on hard fork
    16 from block 1 breaks, hence the mismatch allowed; its ring database is
    kept in the scratch directory, never the user's."""
    with socket.socket() as port:
        port.bind(('127.0.0.1', 0))
        rpc_port = port.getsockname()[1]
    url = f'http://127.0.0.1:{rpc_port}'
    with open(directory / 'official.log', 'w') as log:
        process = subprocess.Popen([str(pathlib.Path(monerod).with_name('monero-wallet-rpc')),
            '--allow-mismatched-daemon-version', '--shared-ringdb-dir', str(directory / 'ringdb'),
            '--wallet-dir', str(directory / 'official'), '--rpc-bind-ip', '127.0.0.1',
            '--rpc-bind-port', str(rpc_port), '--disable-rpc-login', '--non-interactive',
            '--daemon-address', daemon.removeprefix('http://'), '--trusted-daemon',
            '--log-file', str(directory / 'official-wallet.log')], stdout=log, stderr=log)
        def call(method, **params):
            request = {'jsonrpc': '2.0', 'id': '0', 'method': method, 'params': params}
            answer = json.load(urllib.request.urlopen(url + '/json_rpc', json.dumps(request).encode(), timeout=120))
            assert 'error' not in answer, (method, answer)
            return answer['result']
        try:
            for _ in range(100):
                try:
                    call('get_version')
                    break
                except OSError:
                    assert process.poll() is None, (directory / 'official.log').read_text()
                    time.sleep(.1)
            else:
                raise AssertionError('monero-wallet-rpc did not start')
            yield call
        finally:
            process.terminate()
            try: process.wait(timeout=15)
            except subprocess.TimeoutExpired:
                process.kill(); process.wait()


def official_keys(monerod, directory, daemon, seed, name):
    """The wallet `seed` restores in the official wallet: the path of its key
    images, as monero-wallet-cli's `export_key_images all` writes them, and
    its private spend key. The wallet looks ahead past the subaddresses the
    test pays, which wallet2's default lookahead of 50 accounts and 200
    addresses does not reach."""
    with official_wallet(monerod, directory, daemon) as official:
        official('restore_deterministic_wallet', filename=name, password='', seed=seed, restore_height=0)
        official('set_subaddress_lookahead', major_idx=60, minor_idx=400)
        official('rescan_blockchain')
        spend_key = official('query_key', key_type='spend_key')['key']
        official('store')
        official('close_wallet')
    path = directory / f'{name}.key-images'
    subprocess.run([str(pathlib.Path(monerod).with_name('monero-wallet-cli')),
                    '--wallet-file', str(directory / 'official' / name), '--password', '', '--offline',
                    '--shared-ringdb-dir', str(directory / 'ringdb'), '--log-file', str(directory / 'cli.log'),
                    'export_key_images', 'all', str(path)],
                   stdin=subprocess.DEVNULL, capture_output=True, check=True, timeout=120)
    return path, spend_key


def build_owned(spectra, name, *args):
    """A send built as the app builds it. Decoy selection is random and a
    regtest chain is small: a round limit is retried, nothing else."""
    for _ in range(5):
        built = json.loads(spectra.process('send', 'build-owned', name, '--holding', 'monero:native', *args).stdout)
        if 'artifact' in built:
            return built['artifact']
        assert 'decoy selection round limit' in built['error'], built
    raise AssertionError('decoy selection kept failing')


def history_row(spectra, name, txid):
    [row] = [row for row in spectra.run('history', name)['transactions'] if row['hash'] == txid]
    return row


def payer_accounts(monerod, directory, daemon, endpoint, wallet, address, receiver):
    """A second wallet funded in two accounts pays from its richest, and the
    official wallet RPC restored from its seed checks each send from the
    chain. `wallet` holds unlocked funds at `address`; `receiver` is one of
    its subaddresses."""
    seed = next(v['phrase'] for v in fixture('monero-phrases.json')['electrum'] if v['language'] == 'en')
    payer = Spectra(directory / 'payer', SCAN, SPECTRA_SEED=seed, SPECTRA_PASSWORD='fixture-password')
    payer.run('wallet', 'import', '--chain', 'monero', '--name', 'Payer')
    payer.run('endpoints','add','--chain','monero','--api','monero-daemon-rpc','--capabilities','fee,broadcast,verification',endpoint)
    spare = payer.run('send', 'identity', 'Payer')['address']
    with official_wallet(monerod, directory, daemon) as official:
        official('restore_deterministic_wallet', filename='payer', password='', seed=seed, restore_height=0)
        official('create_account'); official('create_account')
        savings = official('create_address', account_index=2, count=3)['addresses'][-1]

        # One transaction funds account 2 and account 0; the payer sees
        # it in the pool, then in its block.
        wallet.run('send', 'sync-monero', 'LocalXmr')
        wallet.run('refresh', '--wallet', 'LocalXmr')
        # The regtest daemon's fastest rate is fifty times its normal
        # one: half an XMR for the send below.
        funding = build_owned(wallet, 'LocalXmr', '--to', savings, '--amount', '5', '--pay', f'{spare}=0.2')
        assert funding['additional_payments'] == [{'address': spare, 'amount': '0.2'}], funding
        funding = wallet.sign_and_broadcast(funding, endpoint)
        payer.run('send', 'sync-monero', 'Payer')
        seen = history_row(payer, 'Payer', funding['transaction_hash'])
        assert (seen['status'], seen['block_height'], seen['kind'], seen['amount']) == \
            ('pending', None, 'receive', '5.2'), seen
        rpc(daemon, 'generateblocks', {'wallet_address': address, 'amount_of_blocks': 11})
        payer.run('send', 'sync-monero', 'Payer')
        mined = history_row(payer, 'Payer', funding['transaction_hash'])
        assert mined['status'] == 'confirmed' and mined['block_height'] > 0, mined
        payer.run('refresh', '--wallet', 'Payer')

        # A send spends from one account, so the most it can send is
        # account 2's, less a fee bound.
        quote = payer.run('send', 'preview', 'Payer', '--holding', 'monero:native', '--amount', '0.3')['preview']
        assert quote['preview']['spendable_balance'] == '5.2', quote
        assert 5 * PICONEROS - PICONEROS // 100 < piconeros(quote['preview']['max_sendable']) < 5 * PICONEROS, quote

        # Two recipients, one a subaddress, at the fastest priority.
        pay = ('--to', receiver, '--amount', '0.3', '--pay', f'{address}=0.05')
        normal = build_owned(payer, 'Payer', *pay)
        fastest = build_owned(payer, 'Payer', *pay, '--priority', 'fastest')
        fee = piconeros(fastest['review']['network_fee']['amount'])
        assert fastest['review']['network_fee']['bound'] == 'exact', fastest
        assert fee > piconeros(normal['review']['network_fee']['amount']), (fastest, normal)
        assert piconeros(fastest['review']['total']) == piconeros('0.35') + fee, fastest
        sent = payer.sign_and_broadcast(fastest, endpoint)
        # In the pool: account 2's output is spent, account 0's is not.
        pending = payer.run('send', 'sync-monero', 'Payer')['sync']
        assert pending['unlocked_piconeros'] == piconeros('0.2'), pending
        out = history_row(payer, 'Payer', sent['transaction_hash'])
        assert (out['status'], out['kind'], out['amount']) == ('pending', 'send', '0.35'), out
        rpc(daemon, 'generateblocks', {'wallet_address': address, 'amount_of_blocks': 11})
        official('refresh')
        assert official('get_balance', account_index=0)['balance'] == piconeros('0.2')
        [change] = [row for row in official('get_balance', account_index=2)['per_subaddress'] if row['balance']]
        assert (change['address_index'], change['balance']) == (0, 5 * PICONEROS - piconeros('0.35') - fee), change

        # Each payment proven to the official wallet's check.
        proof = payer.run('wallet', 'prove-payment', 'Payer', '--txid', sent['transaction_hash'])['proof']
        assert len(proof['txKey']) == 64 * 4, proof
        assert proof['payments'] == [{'address': receiver, 'amount': '0.3'},
                                     {'address': address, 'amount': '0.05'}], proof
        for payment in proof['payments']:
            checked = official('check_tx_key', txid=sent['transaction_hash'], tx_key=proof['txKey'],
                               address=payment['address'])
            assert checked['received'] == piconeros(payment['amount']) and not checked['in_pool'], checked

        # Spectra's payment proofs, checked by the official wallet: the
        # payer's OutProofs, and the recipient's InProof with its view key.
        for prover, name, target, amount, kind in ((payer, 'Payer', receiver, '0.3', 'OutProofV2'),
                                                   (payer, 'Payer', address, '0.05', 'OutProofV2'),
                                                   (wallet, 'LocalXmr', receiver, '0.3', 'InProofV2')):
            signature = prover.run('wallet', 'prove-transaction', name, '--txid', sent['transaction_hash'],
                                   '--address', target, '--message', 'spectra')['signature']
            assert signature.startswith(kind), signature
            checked = official('check_tx_proof', txid=sent['transaction_hash'], address=target,
                               message='spectra', signature=signature)
            assert checked['good'] and checked['received'] == piconeros(amount) and not checked['in_pool'], checked
        # The official wallet's InProof, checked by Spectra.
        theirs = official('get_tx_proof', txid=funding['transaction_hash'], address=savings,
                          message='official')['signature']
        checked = payer.run('wallet', 'check-transaction-proof', '--chain', 'monero', '--txid',
                            funding['transaction_hash'], '--address', savings, '--message', 'official',
                            '--signature', theirs)['check']
        assert checked['good'] and piconeros(checked['received']) == 5 * PICONEROS, checked
        assert checked['confirmations'] > 10 and not checked['inPool'], checked
        payer.fail('wallet', 'check-transaction-proof', '--chain', 'monero', '--txid', funding['transaction_hash'],
                   '--address', savings, '--message', 'other', '--signature', theirs)

        # Spend proofs both ways.
        spend = payer.run('wallet', 'prove-spend', 'Payer', '--txid', sent['transaction_hash'],
                          '--message', 'spectra')['signature']
        assert official('check_spend_proof', txid=sent['transaction_hash'], message='spectra',
                        signature=spend)['good'], spend
        theirs = official('get_spend_proof', txid=sent['transaction_hash'], message='official')['signature']
        assert payer.run('wallet', 'check-spend-proof', '--chain', 'monero', '--txid', sent['transaction_hash'],
                         '--message', 'official', '--signature', theirs)['good']
        payer.fail('wallet', 'check-spend-proof', '--chain', 'monero', '--txid', sent['transaction_hash'],
                   '--message', 'other', '--signature', theirs)

        # The account sent whole: its maximum, and what the fee bound
        # left over, empty it.
        payer.run('send', 'sync-monero', 'Payer')
        whole = official('get_balance', account_index=2)['unlocked_balance']
        most = payer.run('send', 'preview', 'Payer', '--holding', 'monero:native',
                         '--amount', '0.1')['preview']['preview']['max_sendable']
        sweep = build_owned(payer, 'Payer', '--to', address, '--amount', most)
        paid = piconeros(sweep['amount'])
        assert paid >= piconeros(most), (sweep, most)
        assert paid + piconeros(sweep['review']['network_fee']['amount']) == whole, (sweep, whole)
        swept = payer.sign_and_broadcast(sweep, endpoint)
        rpc(daemon, 'generateblocks', {'wallet_address': address, 'amount_of_blocks': 11})
        official('refresh')
        assert official('get_balance', account_index=2)['balance'] == 0
        assert official('get_balance', account_index=0)['balance'] == piconeros('0.2')
        proof = payer.run('wallet', 'prove-payment', 'Payer', '--txid', swept['transaction_hash'])['proof']
        [payment] = proof['payments']
        checked = official('check_tx_key', txid=swept['transaction_hash'], tx_key=proof['txKey'],
                           address=address)
        assert checked['received'] == paid == piconeros(payment['amount']), (checked, proof)
        assert payer.run('send', 'sync-monero', 'Payer')['sync']['unlocked_piconeros'] == piconeros('0.2')

        # Reserve proofs both ways: of all the payer holds, and of 0.1 XMR
        # in account 0.
        for reserve in ((), ('--account', '0', '--amount', '0.1')):
            signature = payer.run('wallet', 'prove-reserve', 'Payer', '--message', 'spectra',
                                  *reserve)['signature']
            checked = official('check_reserve_proof', address=spare, message='spectra', signature=signature)
            assert checked['good'] and (checked['total'], checked['spent']) == (piconeros('0.2'), 0), checked
        theirs = official('get_reserve_proof', all=True, message='official')['signature']
        checked = payer.run('wallet', 'check-reserve-proof', '--chain', 'monero', '--address', spare,
                            '--message', 'official', '--signature', theirs)['check']
        assert checked['good'] and (checked['total'], checked['spent']) == ('0.2', '0'), checked
        payer.fail('wallet', 'check-reserve-proof', '--chain', 'monero', '--address', spare,
                   '--message', 'other', '--signature', theirs)
    print('PASS: a pool receipt shown pending then mined; two recipients paid from the richest account at the '
          'fastest priority, its change back in that account; the account sent whole; every payment, spend '
          'and reserve proof checked by the official wallet, and each of its own by Spectra')


def most_in_one(wallet, daemon, endpoint, address):
    """`wallet` holds more outputs than one transaction can spend: the most
    it offers is what its largest ones hold, and the daemon accepts that
    send."""
    wallet.run('send', 'sync-monero', 'LocalXmr')
    wallet.run('refresh', '--wallet', 'LocalXmr')
    quote = wallet.run('send', 'preview', 'LocalXmr', '--holding', 'monero:native', '--amount', '1')['preview']
    spendable, most = (piconeros(quote['preview'][key]) for key in ('spendable_balance', 'max_sendable'))
    whole = build_owned(wallet, 'LocalXmr', '--to', address, '--amount', quote['preview']['max_sendable'])
    # What leaves is what its largest outputs hold, short of everything.
    paid = piconeros(whole['amount']) + piconeros(whole['review']['network_fee']['amount'])
    assert most <= piconeros(whole['amount']) and paid < spendable, (whole['amount'], most, spendable)
    sent = wallet.sign_and_broadcast(whole, endpoint)
    pool = json.load(urllib.request.urlopen(daemon + '/get_transaction_pool', b'{}', timeout=30))
    assert sent['transaction_hash'] in [tx['id_hash'] for tx in pool['transactions']], pool
    print(f'PASS: a wallet with more outputs than one transaction spends offers its largest '
          f'({paid * 100 // spendable}% of its balance), and the daemon accepts that send')


class Proxy(Handler):
    """The daemon, reporting itself a mainnet node."""

    def do_POST(self):
        body = self.raw_body()
        if self.path == '/send_raw_transaction': self.state['submissions'].append(body)
        raw = urllib.request.urlopen(self.state['daemon'] + self.path, body, timeout=120).read()
        if self.path == '/get_info':
            info = json.loads(raw)
            assert info['nettype'] == 'fakechain' and info['offline']
            info['nettype'] = 'mainnet'
            raw = json.dumps(info).encode()
        self.reply_bytes(raw, content_type='application/json')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(usage='%(prog)s [path/to/spectra] --monerod PATH', description=__doc__)
    parser.add_argument('--monerod', required=True, help='the official daemon, verified')
    monerod = str(pathlib.Path(parser.parse_args(ARGS).monerod).resolve())
    with scratch('monero-regtest') as directory, regtest(monerod, directory) as daemon, \
            serve(Proxy, daemon=daemon, submissions=[]) as proxy:
        submissions, endpoint = proxy.state['submissions'], proxy.url
        spectra = Spectra(directory, SCAN, SPECTRA_SEED=MONERO_SEED, SPECTRA_PASSWORD='fixture-password')
        wallet, restore, watch = spectra / 'wallet', spectra / 'restored', spectra / 'viewonly'
        wallet.run('wallet', 'import', '--chain', 'monero', '--name', 'LocalXmr')
        wallet.run('endpoints','add','--chain','monero','--api','monero-daemon-rpc','--capabilities','fee,broadcast,verification',endpoint)
        address = wallet.run('send', 'identity', 'LocalXmr')['address']
        rpc(daemon, 'generateblocks', {'wallet_address': address, 'amount_of_blocks': 180})
        synced = wallet.run('send', 'sync-monero', 'LocalXmr')['sync']
        assert synced['complete'] and synced['unlocked_piconeros'] > 0
        assert wallet.run('send', 'monero-status', 'LocalXmr')['sync'] == synced
        def build():
            return wallet.run('send', 'build', 'LocalXmr', '--to', address,
                              '--amount', '0.001', '--endpoint', endpoint)['artifact']
        prepared, competing = build(), build()
        signed = wallet.run('send', 'sign', prepared['id'], '--review-digest', prepared['review_digest'], '--endpoint', endpoint)['artifact']
        assert not submissions, 'build/sign must not broadcast'
        wallet.fail('send', 'sign', competing['id'], '--review-digest', competing['review_digest'], '--endpoint', endpoint)
        assert wallet.run('send', 'inspect', prepared['id'])['artifact'] == signed
        accepted = wallet.run('send', 'broadcast-signed', prepared['id'], '--endpoint', endpoint, '--yes')['artifact']
        assert accepted['attempts'][-1]['outcome'] == 'Accepted', accepted
        assert len(submissions) == 1
        pool = json.load(urllib.request.urlopen(daemon+'/get_transaction_pool', b'{}', timeout=30))
        assert pool['transactions'][0]['id_hash'] == signed['transaction_hash']
        print('PASS: official monerod accepted local CLSAG/Bulletproof+ signing; no early broadcast, durable restart and input reservation verified')

        vectors = fixture('monero-subaddresses.json')['networks'][0]
        subaddress = {(v['account'], v['address']): v['encoded'] for v in vectors['subaddresses']}
        assert vectors['primary'] == address
        # More outputs on chain for decoy selection to draw rings from.
        rpc(daemon, 'generateblocks', {'wallet_address': address, 'amount_of_blocks': 200})
        wallet.run('send', 'sync-monero', 'LocalXmr')
        # The primary address has received, so the next payer gets 0/1.
        fresh = wallet.run('wallet', 'receive', 'LocalXmr')['address']
        assert fresh == subaddress[(0, 1)], fresh
        targets = [(0, 1), (0, 199), (0, 300), (49, 199), (50, 0)]
        def build_to(destination, amount):
            # Decoy selection is random and a regtest chain is small:
            # a round limit is retried, nothing else.
            for _ in range(5):
                built = json.loads(wallet.process('send', 'build', 'LocalXmr', '--to', destination,
                                                  '--amount', amount, '--endpoint', endpoint).stdout)
                if 'artifact' in built:
                    return built['artifact']
                assert 'decoy selection round limit' in built['error'], built
            raise AssertionError('decoy selection kept failing')
        for number, target in enumerate(targets):
            artifact = build_to(subaddress[target], f'0.00{11 + number}')
            wallet.run('send', 'sign', artifact['id'], '--review-digest', artifact['review_digest'], '--endpoint', endpoint)
            wallet.run('send', 'broadcast-signed', artifact['id'], '--endpoint', endpoint, '--yes')
        pool = json.load(urllib.request.urlopen(daemon+'/get_transaction_pool', b'{}', timeout=30))
        assert len(pool['transactions']) == len(targets), pool
        # One block holds all five; ten more unlock them.
        rpc(daemon, 'generateblocks', {'wallet_address': address, 'amount_of_blocks': 11})
        used = [{'account': 0, 'address': 300}, {'account': 49, 'address': 199}, {'account': 50, 'address': 0}]
        original = wallet.run('send', 'sync-monero', 'LocalXmr')['sync']
        assert original['complete'] and original['spends_known'] and original['used_subaddresses'] == used, original
        rotated = wallet.run('wallet', 'receive', 'LocalXmr')['address']
        assert rotated not in subaddress.values(), rotated

        # The phrase, restored elsewhere, finds every subaddress again.
        restore.run('wallet', 'import', '--chain', 'monero', '--name', 'RestoredXmr')
        restore.run('endpoints','add','--chain','monero','--api','monero-daemon-rpc','--capabilities','fee,broadcast,verification',endpoint)
        restored = restore.run('send', 'sync-monero', 'RestoredXmr')['sync']
        assert restored['used_subaddresses'] == used, restored
        assert restored['unlocked_piconeros'] == original['unlocked_piconeros'], (restored, original)
        assert restore.run('wallet', 'receive', 'RestoredXmr')['address'] == rotated
        # A restart scans on from where it stopped.
        assert restore.run('send', 'monero-status', 'RestoredXmr')['sync'] == restored

        # The view key alone: what arrived, never what left.
        view = vectors['private_view_key']
        other = view[:-2] + ('00' if view[-2:] != '00' else '01')
        watch.fail('wallet', 'watch', '--chain', 'monero', '--name', 'ViewXmr', '--address', address,
                      '--view-key', other)
        watch.fail('wallet', 'watch', '--chain', 'monero', '--name', 'ViewXmr', '--address', subaddress[(0, 1)],
                      '--view-key', view)
        watch.run('wallet', 'watch', '--chain', 'monero', '--name', 'ViewXmr', '--address', address,
                     '--view-key', view)
        watch.run('endpoints','add','--chain','monero','--api','monero-daemon-rpc','--capabilities','fee,broadcast,verification',endpoint)
        watched = watch.run('send', 'sync-monero', 'ViewXmr')['sync']
        assert watched['complete'] and not watched['spends_known'], watched
        assert watched['used_subaddresses'] == used, watched
        assert watched['unlocked_piconeros'] > restored['unlocked_piconeros'], (watched, restored)
        assert watch.run('wallet', 'receive', 'ViewXmr')['address'] == rotated
        watch.fail('send', 'build', 'ViewXmr', '--to', address, '--amount', '0.001', '--endpoint', endpoint)
        assert watch.run('send', 'monero-status', 'ViewXmr')['sync'] == watched
        rpc(daemon, 'generateblocks', {'wallet_address': address, 'amount_of_blocks': 1})
        later = watch.run('send', 'sync-monero', 'ViewXmr')['sync']
        assert later['scanned_height'] == watched['scanned_height'] + 1, (later, watched)
        # The key images monero-wallet-cli exports from the seed show the
        # view key what it spent: it scans again and balances as the phrase
        # does.
        images, spend_key = official_keys(monerod, directory, daemon, MONERO_SEED, 'localxmr')
        imported = watch.run('wallet', 'import-key-images', 'ViewXmr', '--file', str(images))['import']
        assert imported['matched'] == imported['inFile'] > 0, imported
        imaged = watch.run('send', 'sync-monero', 'ViewXmr')['sync']
        assert imaged['spends_known'] and imaged['complete'], imaged
        assert imaged['unlocked_piconeros'] == restore.run('send', 'sync-monero', 'RestoredXmr')['sync'][
            'unlocked_piconeros'], imaged
        # The phrase gives the watched wallet its spend key: it scans
        # again and sees what it spent.
        upgraded = watch.run('wallet', 'import', '--chain', 'monero', '--name', 'Upgraded')
        assert upgraded['wallet']['name'] == 'ViewXmr', upgraded
        synced = watch.run('send', 'sync-monero', 'ViewXmr')['sync']
        again = restore.run('send', 'sync-monero', 'RestoredXmr')['sync']
        assert synced['spends_known'] and synced['unlocked_piconeros'] == again['unlocked_piconeros'], \
            (synced, again)
        # The official wallet's spend key restores the same wallet elsewhere:
        # every subaddress, every spend, and a send it signs.
        keyed = spectra / 'keyed'
        keyed.run('wallet', 'import', '--chain', 'monero', '--name', 'KeyXmr', '--private-key-env', 'SPECTRA_KEY',
                  '--restore-height', '0', env={'SPECTRA_KEY': spend_key})
        keyed.run('endpoints','add','--chain','monero','--api','monero-daemon-rpc','--capabilities','fee,broadcast,verification',endpoint)
        assert keyed.run('send', 'identity', 'KeyXmr')['address'] == address
        from_key = keyed.run('send', 'sync-monero', 'KeyXmr')['sync']
        assert from_key['spends_known'] and from_key['used_subaddresses'] == used, from_key
        assert from_key['unlocked_piconeros'] == again['unlocked_piconeros'], (from_key, again)
        built = keyed.run('send', 'build', 'KeyXmr', '--to', address, '--amount', '0.001',
                          '--endpoint', endpoint)['artifact']
        keyed.run('send', 'sign', built['id'], '--review-digest', built['review_digest'], '--endpoint', endpoint)
        print('PASS: subaddresses recovered past wallet2 lookahead edges across accounts, receive rotation, '
              'restart, a view-only wallet that cannot sign, sees its spends from official key images and '
              'upgrades in place, and the official spend key restoring the wallet and signing')

        payer_accounts(monerod, directory, daemon, endpoint, wallet, address, subaddress[(0, 1)])
        most_in_one(wallet, daemon, endpoint, address)
