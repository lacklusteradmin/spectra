#!/usr/bin/env python3
"""ICP and transparent Zcash sends staged across processes, against loopback
providers; no real funds or keys.

Each network's transfer is built, signed and broadcast in its own process:
nothing is submitted before `broadcast-signed --yes`, the signed send is read
back as signed, and a retry submits the same bytes. A transparent Zcash send
then spends the coin chosen and pays two recipients and its change, for
ZIP-317's fee of one input and three outputs. What each stage checks is
core's, tested with `cargo test`.
"""
import hashlib
import json

from harness import ABANDON, Handler, Spectra, b58decode, b58encode, scratch, serve

NETWORK = {'blockchain': 'Internet Computer', 'network': '00000000000000020101'}
DEFAULT_COINS = [('11' * 32, 2, 1_000_000)]
# Two coins of the options wallet's address; the second is chosen.
CHOSEN = ('22' * 32, 0, 500_000)
COINS = [('33' * 32, 1, 2_000_000), CHOSEN]


def t_address(seed):
    """A mainnet transparent P2PKH address (t1…) of a 20-byte hash."""
    payload = bytes.fromhex('1cb8') + hashlib.sha256(seed).digest()[:20]
    return b58encode(payload + hashlib.sha256(hashlib.sha256(payload).digest()).digest()[:4])


def p2pkh_output(address, value):
    """A transparent output paying `address` `value` zatoshis, as hex."""
    script = '76a914' + b58decode(address)[2:22].hex() + '88ac'
    return value.to_bytes(8, 'little').hex() + '19' + script


class Node(Handler):
    def do_GET(self):
        state = self.state
        if self.path == '/api/v2/block-index/0':
            return self.reply({'blockHash': state['genesis']})
        if self.path == '/api/v2':
            return self.reply({'backend': {'blocks': state['height'],
                                           'consensus': {'chaintip': state['branch'], 'nextblock': state['branch']}}})
        if self.path.startswith('/api/v2/utxo/'):
            address = self.path.rsplit('/', 1)[1]
            return self.reply([{'txid': txid, 'vout': vout, 'value': str(value), 'confirmations': 100}
                               for txid, vout, value in state['coins'].get(address, DEFAULT_COINS)])
        if self.path.startswith('/api/v2/address/'):
            address = self.path.split('/')[4].split('?')[0]
            held = sum(value for _, _, value in state['coins'].get(address, []))
            return self.reply({'address': address, 'balance': str(held), 'unconfirmedBalance': '0',
                               'txs': len(state['coins'].get(address, [])), 'unconfirmedTxs': 0})
        raise AssertionError(self.path)

    def do_POST(self):
        state = self.state
        raw = self.raw_body()
        if self.path == '/api/v2/sendtx/':
            state['submitted'].append(raw.decode())
            return self.reply({'result': state['expected']})
        body = json.loads(raw)
        if self.path == '/network/list':
            return self.reply({'network_identifiers': [NETWORK]})
        if self.path == '/construction/preprocess':
            return self.reply({'options': {'request_types': ['TRANSACTION']}})
        if self.path == '/construction/metadata':
            return self.reply({'suggested_fee': [{'value': '10000', 'currency': {'symbol': 'ICP', 'decimals': 8}}]})
        if self.path == '/construction/submit':
            assert body['network_identifier'] == NETWORK
            assert body['signed_transaction']
            state['submitted'].append(body['signed_transaction'])
            return self.reply({'transaction_identifier': {'hash': state['expected']}})
        raise AssertionError(self.path)


if __name__ == '__main__':
    # NU7 is the network's upgrade since block 3,543,405.
    with serve(Node, submitted=[], expected='', coins={}, branch='77190ad9', height=3620000,
               genesis='00040fe8ec8471911baa1db1266ea15dd06b4a8a5c453883c000b031973dce08') as node, \
            scratch('icp-zec') as directory:
        state, url = node.state, node.url
        spectra = Spectra(directory, SPECTRA_PASSWORD='fixture-password', SPECTRA_SEED=ABANDON)
        for chain, name in [('internet-computer', 'IcpStages'), ('zcash', 'ZecStages')]:
            spectra.run('wallet', 'import', '--chain', chain, '--name', name)
            icp = chain == 'internet-computer'
            spectra.run('endpoints', 'add', '--chain', chain, '--api', 'icp-rosetta' if icp else 'blockbook',
                        '--capabilities', ('balance,history,fee,broadcast,verification' if icp else 'balance,history,broadcast,verification,utxo'),
                        url)
            # Sending back to the derived account is a protocol fixture, no real network.
            destination = spectra.run('send', 'identity', name)['address']
            before = len(state['submitted'])
            prepared = spectra.run('send', 'build', name, '--to', destination, '--amount', '0.001',
                                   '--endpoint', url)['artifact']
            assert prepared['stage'] == 'Prepared' and len(state['submitted']) == before
            signed = spectra.run('send', 'sign', prepared['id'], '--review-digest', prepared['review_digest'],
                                 '--endpoint', url)['artifact']
            assert signed['stage'] == 'Signed' and len(state['submitted']) == before
            assert spectra.run('send', 'inspect', prepared['id'])['artifact'] == signed
            state['expected'] = signed['transaction_hash']
            assert len(state['expected']) == 64
            sent = spectra.run('send', 'broadcast-signed', prepared['id'], '--endpoint', url, '--yes')['artifact']
            assert sent['attempts'][-1]['outcome'] == 'Accepted', sent
            spectra.run('send', 'broadcast-signed', prepared['id'], '--endpoint', url, '--yes')
            assert len(state['submitted']) == before + 2 and state['submitted'][-1] == state['submitted'][-2]
            print(f'PASS {chain}: build, sign and broadcast in separate processes, and an identical retry')

        # A transparent Zcash send from the coin chosen, to two recipients.
        spectra.run('endpoints', 'custom-only', '--chain', 'zcash', 'true')
        own = spectra.run('wallet', 'show', 'ZecStages')['wallet']['address']
        state['coins'][own] = COINS
        assert spectra.run('balance', 'ZecStages')['smallestUnit'] == '2500000'
        first, second = t_address(b'first'), t_address(b'second')
        built = spectra.run('send', 'build-owned', 'ZecStages', '--holding', 'zcash:native', '--to', first,
                            '--amount', '0.001', '--pay', f'{second}=0.002',
                            '--coin', f'{CHOSEN[0]}:{CHOSEN[1]}')['artifact']
        assert built['additional_payments'] == [{'address': second, 'amount': '0.002'}], built
        assert (built['review']['network_fee']['amount'], built['review']['network_fee']['bound']) == \
            ('0.00015', 'exact'), built['review']
        refused = spectra.fail('send', 'build-owned', 'ZecStages', '--holding', 'zcash:native', '--to', first,
                               '--amount', '0.001', '--fee-rate', '3', code=3)
        assert 'does not take that option' in refused['error'], refused
        signed = spectra.run('send', 'sign', built['id'], '--review-digest', built['review_digest'],
                             '--endpoint', url)['artifact']
        raw = signed['signed_payload']
        # One input, the chosen coin; then the two payments and the change.
        assert raw[42:114] == bytes.fromhex(CHOSEN[0])[::-1].hex() + CHOSEN[1].to_bytes(4, 'little').hex(), raw
        change = CHOSEN[2] - 100_000 - 200_000 - 15_000
        outputs = '03' + p2pkh_output(first, 100_000) + p2pkh_output(second, 200_000) + p2pkh_output(own, change)
        assert outputs + '000000' == raw[-len(outputs) - 6:], raw
        state['expected'] = signed['transaction_hash']
        sent = spectra.run('send', 'broadcast-signed', built['id'], '--endpoint', url, '--yes')['artifact']
        assert sent['attempts'][-1]['outcome'] == 'Accepted' and state['submitted'][-1] == raw, sent
        print('PASS zcash: the coin chosen pays two recipients and its change, for ZIP-317\'s fee')
