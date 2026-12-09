#!/usr/bin/env python3
"""A Bitcoin phrase wallet's dapps against a loopback Esplora and UniSat
Ordinals indexer, each step a process of its own: a page reads nothing until
the user connects it, the connection outlives the process that made it, a
dapp's PSBT is reviewed in one process and signed, finalized and broadcast
with the review's digest in another, once, and a disconnected page reads
nothing again. The review, the inputs the wallet signs and the refusals are
tested in core (core/src/send/tests/bitcoin_dapp.rs against bitcoinjs-lib,
and core/src/service/tests/send_stage_utxo.rs)."""
import base64
import json
from urllib.parse import unquote, urlsplit

from harness import Handler, Spectra, scratch, segwit_script, serve, unisat_available
from multisig_psbt import BLOCK_ONE, NETWORK, PHRASES, txid

ORIGIN = 'https://dapp.example'
RECIPIENT = NETWORK['psbt']['recipient']['address']


def transaction(inputs, outputs):
    """A version-2 transaction without witnesses: `inputs` are (txid,
    vout), `outputs` (script hex, value)."""
    raw = (2).to_bytes(4, 'little') + bytes([len(inputs)])
    for spent, vout in inputs:
        raw += bytes.fromhex(spent)[::-1] + vout.to_bytes(4, 'little') + b'\x00' + b'\xfd\xff\xff\xff'
    raw += bytes([len(outputs)])
    for script, value in outputs:
        raw += value.to_bytes(8, 'little') + bytes([len(script) // 2]) + bytes.fromhex(script)
    return (raw + (0).to_bytes(4, 'little')).hex()


def psbt(unsigned):
    """A PSBT of `unsigned` and nothing else, base64: its global map, then
    an empty map per input and per output."""
    tx = bytes.fromhex(unsigned)
    assert len(tx) < 0xfd
    inputs = tx[4]
    outputs = tx[5 + inputs * 41]
    maps = b'\x00' * (inputs + outputs)
    return base64.b64encode(b'psbt\xff\x01\x00' + bytes([len(tx)]) + tx + b'\x00' + maps).decode()


class Node(Handler):
    def text(self, value):
        self.reply_bytes(value.encode(), content_type='text/plain')

    def do_GET(self):
        parts = unquote(urlsplit(self.path).path).strip('/').split('/')
        if parts == ['block-height', '1']:
            return self.text(BLOCK_ONE)
        if parts == ['ordinals', 'v1', 'indexer', 'height', '1', 'block']:
            return self.reply({'code': 0, 'msg': 'ok', 'data': {'id': BLOCK_ONE, 'height': 1}})
        if parts[:4] == ['ordinals', 'v1', 'indexer', 'address'] and parts[5:] == ['available-utxo-data']:
            return self.reply(unisat_available(parts[4], self.state['funds'].get(parts[4], [])))
        known = {txid(raw): raw for raw in self.state['transactions'] + self.state['broadcasts']}
        if parts[0] == 'tx' and parts[2:] == ['hex'] and parts[1] in known:
            return self.text(known[parts[1]])
        self.send_error(404, self.path)

    def do_POST(self):
        body = self.raw_body().decode()
        if self.path.rstrip('/') == '/tx':
            self.state['broadcasts'].append(body)
            return self.text(txid(body))
        self.send_error(404, self.path)


def call(method, *params):
    return json.dumps(dict(id=1, method=method, params=list(params)))


if __name__ == '__main__':
    with serve(Node, funds={}, transactions=[], broadcasts=[]) as node, scratch('dapp-bitcoin') as directory:
        spectra = Spectra(directory, SPECTRA_SEED=PHRASES[0])
        spectra.run('wallet', 'import', '--chain', 'bitcoin', '--name', 'Bitcoin', '--no-password')
        spectra.run('endpoints', 'add', '--chain', 'bitcoin', '--api', 'esplora',
                    '--capabilities', 'balance,history,utxo,fee,broadcast,verification', node.url)
        spectra.run('endpoints', 'add', '--chain', 'bitcoin', '--api', 'unisat-open-api',
                    '--capabilities', 'verification,ordinals', f'{node.url}/ordinals')
        spectra.run('endpoints', 'custom-only', '--chain', 'bitcoin', 'true')
        own = spectra.run('wallet', 'show', 'Bitcoin')['wallet']['address']
        funding = transaction([('11' * 32, 0)], [(segwit_script(own), 100_000)])
        node.state['transactions'].append(funding)
        node.state['funds'][own] = [(txid(funding), 0, 100_000)]

        def request(*args):
            return spectra.run('dapp', 'request', 'Bitcoin', '--origin', ORIGIN, '--request', call(*args))

        def approve(approval, *args):
            return spectra.run('dapp', 'approve', 'Bitcoin', '--origin', ORIGIN, '--request', call(*args),
                               '--digest', approval['digest'])['answer']

        assert request('getAccounts')['answer']['error']['code'] == -32002
        connect = request('connect')['approval']
        assert connect['request'] == dict(kind='connect') and not connect['signs'], connect
        [account] = approve(connect, 'connect')['result']
        assert account['address'] == own and account['addressType'] == 'p2wpkh', account
        assert [c['origin'] for c in spectra.run('dapp', 'connections', 'Bitcoin')['connections']] == [ORIGIN]
        assert request('getAccounts')['answer']['result'] == [account]

        spend = psbt(transaction([(txid(funding), 0)], [(segwit_script(RECIPIENT), 99_000)]))
        asked = ('signPsbt', spend, None, True, True)
        review = request(*asked)['approval']
        assert review['signs'] and review['request']['kind'] == 'signPsbt', review
        reviewed = review['request']['review']
        assert (reviewed['coinChange'], reviewed['fee'], reviewed['signedInputs'], reviewed['broadcasts']) == (
            '-0.001', '0.00001', 1, True), reviewed
        assert reviewed['outputs'] == [dict(address=RECIPIENT, amount='0.00099', data=None, runestone=False)]
        declined = spectra.run('dapp', 'decline', '--request', call(*asked))['answer']
        assert declined['error']['code'] == -32000, declined
        assert not node.state['broadcasts']
        sent = approve(review, *asked)['result']
        [raw] = node.state['broadcasts']
        assert sent['txid'] == txid(raw), (sent, raw)
        assert raw[8:12] == '0001' and bytes.fromhex(raw)[6 + 1:6 + 33][::-1].hex() == txid(funding), raw

        spectra.run('dapp', 'disconnect', 'Bitcoin', '--origin', ORIGIN)
        assert request('getAccounts')['answer']['error']['code'] == -32002
        assert spectra.run('dapp', 'connections', 'Bitcoin')['connections'] == []
    print('PASS bitcoin dapps: connected across processes, a PSBT reviewed then signed, finalized and broadcast '
          'once, disconnected')
