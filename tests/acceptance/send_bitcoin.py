#!/usr/bin/env python3
"""A Bitcoin phrase wallet's sends against a loopback Esplora and UniSat
Ordinals indexer, across processes. A coin frozen in one process is refused
by the next, as is one the Ordinals indexer leaves out; a send spends the
coin it chose, pays two recipients and an OP_RETURN memo, is signed without
being broadcast and broadcast once as signed. A later process replaces it
at a higher rate from what it signed: the replacement spends its coin
again, and its record is marked replaced, which `txs show` says in words.

Core's tests own the rules: selection, outputs, fees, BIP-125's floor and
child-pays-for-parent (core/src/service/tests/send_stage_utxo.rs)."""
import subprocess
from urllib.parse import unquote, urlsplit

from harness import BINARY, Handler, Spectra, fixture, scratch, segwit_script, serve, unisat_available
from multisig_psbt import BLOCK_ONE, NETWORK, PHRASES, txid

RECIPIENT = NETWORK['psbt']['recipient']['address']
SECOND = next(a['address'] for a in NETWORK['addresses'] if (a['branch'], a['index']) == (0, 1))
PLAIN, FROZEN, INSCRIBED = ('aa' * 32, 0, 100_000), ('bb' * 32, 1, 200_000), ('cc' * 32, 2, 500_000)
REJECTED = 3


class Node(Handler):
    def text(self, value):
        self.reply_bytes(value.encode(), content_type='text/plain')

    def do_GET(self):
        parts = unquote(urlsplit(self.path).path).strip('/').split('/')
        held = self.state['funds'].get(parts[1], []) if len(parts) > 1 else []
        if parts == ['block-height', '1']:
            return self.text(BLOCK_ONE)
        if parts == ['fee-estimates']:
            return self.reply({'1': 3.0, '6': 2.0, '144': 1.0})
        if parts == ['ordinals', 'v1', 'indexer', 'height', '1', 'block']:
            return self.reply({'code': 0, 'msg': 'ok', 'data': {'id': BLOCK_ONE, 'height': 1}})
        # The inscribed coin is left out of the available ones.
        if parts[:4] == ['ordinals', 'v1', 'indexer', 'address'] and parts[5:] == ['available-utxo-data']:
            coins = [coin for coin in self.state['funds'].get(parts[4], []) if coin != INSCRIBED]
            return self.reply(unisat_available(parts[4], coins))
        if parts[0] == 'address' and len(parts) == 2:
            stats = {'funded_txo_sum': sum(v for _, _, v in held), 'spent_txo_sum': 0, 'tx_count': len(held)}
            return self.reply({'address': parts[1], 'chain_stats': stats,
                               'mempool_stats': {'funded_txo_sum': 0, 'spent_txo_sum': 0, 'tx_count': 0}})
        if parts[0] == 'address' and parts[2:3] == ['txs']:
            return self.reply([])
        if parts[0] == 'address' and parts[2:] == ['utxo']:
            return self.reply([{'txid': t, 'vout': n, 'value': v, 'status': {'confirmed': True, 'block_height': 1}}
                               for t, n, v in held])
        # What was broadcast is pending, and served by its bytes.
        sent = {txid(raw): raw for raw in self.state['broadcasts']}
        if parts[0] == 'tx' and parts[2:] == ['status']:
            return self.reply({'confirmed': parts[1] not in sent} | ({} if parts[1] in sent else {'block_height': 1}))
        if parts[0] == 'tx' and parts[2:] == ['hex'] and parts[1] in sent:
            return self.text(sent[parts[1]])
        # Nothing spends what was broadcast.
        if parts[0] == 'tx' and parts[2:] == ['outspends'] and parts[1] in sent:
            return self.reply([{'spent': False}] * output_count(sent[parts[1]]))
        self.send_error(404, self.path)

    def do_POST(self):
        body = self.raw_body().decode()
        if self.path.rstrip('/') == '/tx':
            self.state['broadcasts'].append(body)
            return self.text(txid(body))
        self.send_error(404, self.path)


def first_outpoint(raw):
    """The outpoint a segwit transaction's first input spends."""
    at = 4 + 2 + 1
    return bytes.fromhex(raw[2 * at:2 * (at + 32)])[::-1].hex(), int.from_bytes(bytes.fromhex(raw[2 * (at + 32):2 * (at + 36)]), 'little')


def output_count(raw):
    """How many outputs a segwit transaction has."""
    tx = bytes.fromhex(raw)

    def count(at):
        first = tx[at]
        size = {0xfd: 2, 0xfe: 4, 0xff: 8}.get(first, 0)
        return (int.from_bytes(tx[at + 1:at + 1 + size], 'little') if size else first), at + 1 + size

    inputs, at = count(6)
    for _ in range(inputs):
        script, at = count(at + 36)
        at += script + 4
    return count(at)[0]


def text(spectra, *args):
    """A command's formatted report, as a person reads it without `--json`."""
    env = {key: value for key, value in spectra.env.items() if key != 'CLICOLOR_FORCE'}
    result = subprocess.run([str(BINARY), '--data-dir', str(spectra.directory), *args], capture_output=True,
                            text=True, timeout=spectra.timeout, env=env | {'NO_COLOR': '1'})
    assert result.returncode == 0, (args, result.returncode, result.stdout, result.stderr)
    return result.stdout


def output(script, value):
    """An output as a transaction serializes it."""
    return value.to_bytes(8, 'little').hex() + f'{len(script) // 2:02x}' + script


if __name__ == '__main__':
    with serve(Node, funds={}, broadcasts=[]) as node, scratch('bitcoin') as directory:
        spectra = Spectra(directory, SPECTRA_SEED=PHRASES[0])
        spectra.run('wallet', 'import', '--chain', 'bitcoin', '--name', 'Bitcoin', '--no-password')
        spectra.run('endpoints', 'add', '--chain', 'bitcoin', '--api', 'esplora',
                    '--capabilities', 'balance,history,utxo,fee,broadcast,verification', node.url)
        spectra.run('endpoints', 'add', '--chain', 'bitcoin', '--api', 'unisat-open-api',
                    '--capabilities', 'verification,ordinals', f'{node.url}/ordinals')
        spectra.run('endpoints', 'custom-only', '--chain', 'bitcoin', 'true')
        own = spectra.run('wallet', 'show', 'Bitcoin')['wallet']['address']
        node.state['funds'][own] = [PLAIN, FROZEN, INSCRIBED]
        assert spectra.run('balance', 'Bitcoin')['smallestUnit'] == '800000'

        # Frozen in one process, refused by the next; the inscribed coin is
        # never spent.
        spectra.run('wallet', 'freeze', 'Bitcoin', f'{FROZEN[0]}:{FROZEN[1]}')
        send = ('send', 'build-owned', 'Bitcoin', '--holding', 'bitcoin:native', '--to', RECIPIENT,
                '--amount', '0.0004', '--pay', f'{SECOND}=0.0003', '--memo-text', 'rent', '--fee-rate', '3')
        for coin, reason in [(FROZEN, 'frozen'), (INSCRIBED, 'inscription')]:
            refusal = spectra.fail(*send, '--coin', f'{coin[0]}:{coin[1]}', code=REJECTED)
            assert reason in refusal['error'], refusal
        built = spectra.run(*send, '--coin', f'{PLAIN[0]}:{PLAIN[1]}')['artifact']
        assert built['additional_payments'] == [{'address': SECOND, 'amount': '0.0003'}], built

        signed = spectra.run('send', 'sign', built['id'], '--review-digest', built['review_digest'])['artifact']
        raw = signed['signed_payload']
        assert not node.state['broadcasts'] and first_outpoint(raw) == PLAIN[:2], raw
        for paid in [output(segwit_script(RECIPIENT), 40_000), output(segwit_script(SECOND), 30_000),
                     output('6a0472656e74', 0)]:
            assert paid in raw, (paid, raw)
        spectra.run('send', 'broadcast-signed', signed['id'], '--endpoint', node.url, '--yes')
        assert node.state['broadcasts'] == [raw]
        [pending] = spectra.run('txs', 'replaceable')['replaceable']
        assert pending['transaction'] == signed['id'] and pending['canSpeedUp'], pending

        # Replaced at a higher rate in another process: the same coin, the
        # original's record marked replaced.
        bumped = spectra.run('send', 'bump-fee', signed['id'], '--fee-rate', '20')['artifact']
        assert bumped['operation'] == {'kind': 'replace_transaction', 'replaced': signed['transaction_hash'],
                                       'cancel': False}, bumped
        resigned = spectra.run('send', 'sign', bumped['id'], '--review-digest', bumped['review_digest'])['artifact']
        spectra.run('send', 'broadcast-signed', resigned['id'], '--endpoint', node.url, '--yes')
        assert node.state['broadcasts'] == [raw, resigned['signed_payload']]
        assert first_outpoint(resigned['signed_payload']) == PLAIN[:2]
        original = spectra.run('txs', 'show', signed['id'])['record']
        assert original['status'] == 'failed' and original['failureReason'] == {
            'kind': 'replaced', 'transactionHash': resigned['transaction_hash']}, original
        shown = text(spectra, 'txs', 'show', signed['id'])
        reason = f"replaced · Replaced by transaction {resigned['transaction_hash']}, which pays a higher fee."
        assert reason in shown, shown
        [pending] = spectra.run('txs', 'replaceable')['replaceable']
        assert pending['transaction'] == resigned['id'], pending
    print('PASS bitcoin: a frozen coin refused across processes and an inscribed one never spent; a chosen coin '
          'paying two recipients and a memo, signed then broadcast once; replaced at a higher rate from what was '
          'signed, the original marked replaced and shown so')
