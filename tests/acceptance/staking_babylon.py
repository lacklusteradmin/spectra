#!/usr/bin/env python3
"""Bitcoin staking through Babylon Genesis against one loopback node serving
Esplora, the UniSat Ordinals indexer and a Babylon Genesis REST gateway,
each step a process of its own. A stake is built with a Babylon Genesis
wallet named to register it and signed without anything sent; its broadcast
registers it on Babylon and is refused until the covenant committee signs,
then sends to Bitcoin the very transaction Babylon holds. A data directory
restored from the phrase finds the stake in the wallet's history. The stake
unbonds with the committee's quorum, is refused a withdrawal until the
unbonding has passed, and is then withdrawn to the wallet.

The committee here signs with keys this suite holds, over the BIP-341
script-path sighash it computes itself, and the unbonding transaction's
signatures are checked the same way: neither is core's own output. Scripts,
transactions and refusals are tested in core against btc-staking-ts's vectors
(core/src/staking/babylon/tests.rs, core/src/service/tests/staking_babylon.rs).
"""
import base64
import hashlib
from urllib.parse import unquote, urlsplit

from harness import ABANDON, Handler, Spectra, protobuf, scratch, segwit_script, serve, unisat_available
from multisig_psbt import BLOCK_ONE

REJECTED = 3
HELD, STAKE, UNBONDING, UNBONDING_FEE, STAKING_BLOCKS = 1_000_000, 500_000, 20, 2_000, 1_000
FUNDING = ('aa' * 32, 0, HELD)

# secp256k1 and BIP-340, enough to make the committee's keys and signatures
# and to check the wallet's.
FIELD = 2**256 - 2**32 - 977
ORDER = 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141
GENERATOR = (0x79BE667EF9DCBBAC55A06295CE870B07029BFCDB2DCE28D959F2815B16F81798,
             0x483ADA7726A3C4655DA4FBFC0E1108A8FD17B448A68554199C47D08FFB10D4B8)


def add(a, b):
    if a is None or b is None:
        return a or b
    if a[0] == b[0] and a[1] != b[1]:
        return None
    if a == b:
        slope = 3 * a[0] * a[0] * pow(2 * a[1], FIELD - 2, FIELD)
    else:
        slope = (b[1] - a[1]) * pow(b[0] - a[0], FIELD - 2, FIELD)
    x = (slope * slope - a[0] - b[0]) % FIELD
    return x, (slope * (a[0] - x) - a[1]) % FIELD


def times(point, scalar):
    result = None
    while scalar:
        if scalar & 1:
            result = add(result, point)
        point, scalar = add(point, point), scalar >> 1
    return result


def tagged(tag, data):
    digest = hashlib.sha256(tag.encode()).digest()
    return hashlib.sha256(digest + digest + data).digest()


def x_only(secret):
    return times(GENERATOR, secret)[0].to_bytes(32, 'big')


def sign(secret, message):
    """BIP-340 with no auxiliary randomness."""
    point = times(GENERATOR, secret)
    key = secret if point[1] % 2 == 0 else ORDER - secret
    masked = (key ^ int.from_bytes(tagged('BIP0340/aux', bytes(32)), 'big')).to_bytes(32, 'big')
    public = point[0].to_bytes(32, 'big')
    nonce = int.from_bytes(tagged('BIP0340/nonce', masked + public + message), 'big') % ORDER
    commitment = times(GENERATOR, nonce)
    nonce = nonce if commitment[1] % 2 == 0 else ORDER - nonce
    r = commitment[0].to_bytes(32, 'big')
    challenge = int.from_bytes(tagged('BIP0340/challenge', r + public + message), 'big') % ORDER
    return r + ((nonce + challenge * key) % ORDER).to_bytes(32, 'big')


def verifies(public, message, signature):
    x = int.from_bytes(public, 'big')
    y = pow((pow(x, 3, FIELD) + 7) % FIELD, (FIELD + 1) // 4, FIELD)
    point = (x, y if y % 2 == 0 else FIELD - y)
    challenge = int.from_bytes(tagged('BIP0340/challenge', signature[:32] + public + message), 'big') % ORDER
    r = add(times(GENERATOR, int.from_bytes(signature[32:], 'big')), times(point, ORDER - challenge))
    return r is not None and r[1] % 2 == 0 and r[0] == int.from_bytes(signature[:32], 'big')


# BIP-341's provably unspendable key, which every Babylon tree is under.
NUMS = '50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0'
COMMITTEE = [1, 2, 3]
QUORUM = 2
PROVIDER = x_only(9).hex()
PARAMS = {
    'covenant_pks': [x_only(member).hex() for member in COMMITTEE], 'covenant_quorum': QUORUM,
    'min_staking_value_sat': '100000', 'max_staking_value_sat': '100000000',
    'min_staking_time_blocks': 100, 'max_staking_time_blocks': STAKING_BLOCKS,
    'slashing_pk_script': base64.b64encode(b'\x6a\x07babylon').decode(), 'min_slashing_tx_fee_sat': '1000',
    'slashing_rate': '0.100000000000000000', 'unbonding_time_blocks': UNBONDING,
    'unbonding_fee_sat': str(UNBONDING_FEE), 'delegation_creation_base_gas_fee': '1000',
    'allow_list_expiration_height': '10', 'btc_activation_height': 0,
}


def compact(size):
    return bytes([size]) if size < 0xfd else b'\xfd' + size.to_bytes(2, 'little')


def transaction(raw):
    """A transaction's id, its inputs (outpoint, sequence), outputs (value,
    script), witnesses, and its version and lock time."""
    at = 6 if raw[4:6] == b'\x00\x01' else 4

    def size():
        nonlocal at
        first = raw[at]
        width = {0xfd: 2, 0xfe: 4, 0xff: 8}.get(first, 0)
        at += 1 + width
        return int.from_bytes(raw[at - width:at], 'little') if width else first

    def take(length):
        nonlocal at
        at += length
        return raw[at - length:at]

    inputs = []
    for _ in range(size()):
        outpoint = take(36)
        take(size())
        inputs.append((outpoint, take(4)))
    outputs = []
    for _ in range(size()):
        value = int.from_bytes(take(8), 'little')
        outputs.append((value, take(size())))
    body_end = at
    witnesses = [[take(size()) for _ in range(size())] for _ in inputs] if raw[4:6] == b'\x00\x01' else []
    stripped = raw[:4] + raw[6 if witnesses else 4:body_end] + raw[-4:]
    txid = hashlib.sha256(hashlib.sha256(stripped).digest()).digest()[::-1].hex()
    return dict(txid=txid, stripped=stripped, inputs=inputs, outputs=outputs, witnesses=witnesses,
                version=raw[:4], lock_time=raw[-4:])


def unbonding_leaf(staker):
    """The staking output's unbonding path: the staker and a quorum of the
    committee, its keys in ascending order."""
    script = b'\x20' + staker + b'\xad'
    for index, key in enumerate(sorted(x_only(member) for member in COMMITTEE)):
        script += b'\x20' + key + (b'\xba' if index else b'\xac')
    return script + bytes([0x50 + QUORUM, 0x9c])


def script_path_sighash(tx, prevouts, leaf):
    """BIP-341's signature hash of input 0 spending `leaf`, SIGHASH_DEFAULT."""
    sha = lambda data: hashlib.sha256(data).digest()
    message = b'\x00\x00' + tx['version'] + tx['lock_time']
    message += sha(b''.join(outpoint for outpoint, _ in tx['inputs']))
    message += sha(b''.join(value.to_bytes(8, 'little') for value, _ in prevouts))
    message += sha(b''.join(compact(len(script)) + script for _, script in prevouts))
    message += sha(b''.join(sequence for _, sequence in tx['inputs']))
    message += sha(b''.join(value.to_bytes(8, 'little') + compact(len(script)) + script
                            for value, script in tx['outputs']))
    message += b'\x02' + bytes(4)
    message += tagged('TapLeaf', b'\xc0' + compact(len(leaf)) + leaf) + b'\x00' + b'\xff' * 4
    return tagged('TapSighash', message)


def registration(raw):
    """A submitted `TxRaw`'s `MsgCreateBTCDelegation`, field by field."""
    [body] = [value for number, value in protobuf(raw) if number == 1]
    [message] = [value for number, value in protobuf(body) if number == 1]
    fields = protobuf(message)
    [value] = [value for number, value in fields if number == 2]
    msg = {}
    for number, field in protobuf(value):
        if number == 4:
            msg.setdefault(4, []).append(field)
        else:
            msg[number] = field
    return msg


def unbonding_digest(msg):
    """What the committee signs for a registration: the sighash of its
    unbonding transaction spending its staking output's unbonding path."""
    staking, unbonding = transaction(msg[7]), transaction(msg[12])
    return script_path_sighash(unbonding, [staking['outputs'][0]], unbonding_leaf(msg[3]))


class Node(Handler):
    def text(self, value):
        self.reply_bytes(str(value).encode(), content_type='text/plain')

    def held(self, address):
        script = segwit_script(address)
        return [coin for coin in self.state['coins'] if coin['script'] == script]

    def history(self, address):
        """Esplora's history of `address`, the newest first: every
        transaction taken that pays or spends it."""
        s, script = self.state, segwit_script(address)
        named = lambda value, at: {'scriptpubkey_address': address if at == script else None, 'value': value}
        rows = []
        for raw in reversed(s['sent']):
            tx, spent = transaction(bytes.fromhex(raw)), s['spent'].get(transaction(bytes.fromhex(raw))['txid'], [])
            outputs = [(value, out.hex()) for value, out in tx['outputs']]
            if any(coin['script'] == script for coin in spent) or any(out == script for _, out in outputs):
                height = s['confirmed'].get(tx['txid'])
                rows.append({'txid': tx['txid'], 'fee': 1000,
                             'status': {'confirmed': height is not None, 'block_height': height,
                                        'block_time': height and 1_700_000_000 + height * 600},
                             'vin': [{'prevout': named(coin['value'], coin['script'])} for coin in spent],
                             'vout': [named(value, out) for value, out in outputs]})
        return rows

    def do_GET(self):
        s = self.state
        path, _, _ = self.path.partition('?')
        parts = unquote(urlsplit(path).path).strip('/').split('/')
        if parts[0] == 'babylon':
            return self.babylon(parts[1:])
        if parts == ['block-height', '1']:
            return self.text(BLOCK_ONE)
        if parts == ['blocks', 'tip', 'height']:
            return self.text(s['tip'])
        if parts == ['fee-estimates']:
            return self.reply({'1': 2.0, '6': 2.0, '144': 1.0})
        if parts == ['ordinals', 'v1', 'indexer', 'height', '1', 'block']:
            return self.reply({'code': 0, 'msg': 'ok', 'data': {'id': BLOCK_ONE, 'height': 1}})
        if parts[:4] == ['ordinals', 'v1', 'indexer', 'address'] and parts[5:] == ['available-utxo-data']:
            confirmed = [(c['txid'], c['vout'], c['value']) for c in self.held(parts[4]) if c['height']]
            return self.reply(unisat_available(parts[4], confirmed))
        if parts[0] == 'address' and len(parts) == 2:
            held, count = self.held(parts[1]), len(self.history(parts[1]))
            stats = {'funded_txo_sum': sum(c['value'] for c in held), 'spent_txo_sum': 0,
                     'tx_count': count + (parts[1] == s['owner'])}
            return self.reply({'address': parts[1], 'chain_stats': stats,
                               'mempool_stats': {'funded_txo_sum': 0, 'spent_txo_sum': 0, 'tx_count': 0}})
        if parts[0] == 'address' and parts[2:] == ['txs']:
            return self.reply(self.history(parts[1]))
        if parts[0] == 'address' and parts[2:4] == ['txs', 'chain']:
            return self.reply([])
        if parts[0] == 'address' and parts[2:] == ['utxo']:
            return self.reply([{'txid': c['txid'], 'vout': c['vout'], 'value': c['value'],
                                'status': {'confirmed': c['height'] is not None, 'block_height': c['height']}}
                               for c in self.held(parts[1])])
        if parts[0] == 'tx' and parts[2:] == ['status']:
            height = s['confirmed'].get(parts[1])
            return self.reply({'confirmed': height is not None} | ({'block_height': height} if height else {}))
        self.send_error(404, self.path)

    def babylon(self, parts):
        s = self.state
        provider = {'btc_pk': PROVIDER, 'description': {'moniker': 'Loopback'}, 'commission': '0.05',
                    'slashed_babylon_height': '0', 'slashed_btc_height': 0, 'jailed': False, 'soft_deleted': False}
        if parts == ['cosmos', 'base', 'tendermint', 'v1beta1', 'blocks', 'latest']:
            return self.reply({'block': {'header': {'chain_id': 'bbn-1', 'height': '100'}}})
        if parts[:5] == ['babylon', 'btcstaking', 'v1', 'params', 'btc_height']:
            return self.reply({'params': PARAMS, 'version': 1})
        if parts == ['babylon', 'btcstaking', 'v1', 'params', '1']:
            return self.reply({'params': PARAMS})
        if parts == ['babylon', 'btclightclient', 'v1', 'tip']:
            return self.reply({'header': {'height': s['tip']}})
        if parts == ['babylon', 'btcstaking', 'v1', 'finality_providers']:
            return self.reply({'finality_providers': [provider], 'pagination': {'next_key': None}})
        if parts == ['babylon', 'btcstaking', 'v1', 'finality_providers', PROVIDER, 'finality_provider']:
            return self.reply({'finality_provider': provider})
        if parts[:4] == ['babylon', 'finality', 'v1', 'finality_providers']:
            return self.reply({'finality_providers': [{'btc_pk_hex': PROVIDER, 'voting_power': '1000',
                                                       'jailed': False}]})
        if parts[:4] == ['babylon', 'btcstaking', 'v1', 'btc_delegation']:
            if not s['delegation']:
                return self.reply({'code': 2, 'message':
                                   'codespace btcstaking code 1102: the BTC delegation is not found'}, 500)
            msg, signatures = s['delegation'], s['signatures']
            sigs = [{'pk': key.hex(), 'sig': base64.b64encode(sig).decode()} for key, sig in signatures]
            return self.reply({'btc_delegation': {
                'staker_addr': msg[1].decode(), 'btc_pk': msg[3].hex(), 'fp_btc_pk_list': [k.hex() for k in msg[4]],
                'staking_time': msg[5], 'unbonding_time': msg[11], 'total_sat': str(msg[6]),
                'staking_tx_hex': msg[7].hex(), 'staking_output_idx': 0, 'status_desc': s['status'],
                'params_version': 1, 'covenant_sigs': sigs,
                'undelegation_response': {'covenant_unbonding_sig_list': sigs}}})
        if parts[:4] == ['cosmos', 'auth', 'v1beta1', 'accounts']:
            return self.reply({'account': {'@type': '/cosmos.auth.v1beta1.BaseAccount', 'address': parts[4],
                                           'account_number': '42', 'sequence': str(s['sequence'])}})
        if parts[:3] == ['cosmos', 'bank', 'v1beta1'] and parts[-1] == 'by_denom':
            return self.reply({'balance': {'denom': 'ubbn', 'amount': '1000000'}})
        self.send_error(404, self.path)

    def do_POST(self):
        s = self.state
        if self.path == '/babylon/cosmos/tx/v1beta1/simulate':
            return self.reply({'gas_info': {'gas_wanted': '0', 'gas_used': '1000000'}})
        if self.path == '/babylon/cosmos/tx/v1beta1/txs':
            raw = base64.b64decode(self.body()['tx_bytes'])
            s['registered'].append(raw)
            s['delegation'], s['status'], s['sequence'] = registration(raw), 'PENDING', s['sequence'] + 1
            return self.reply({'tx_response': {'code': 0, 'txhash': hashlib.sha256(raw).hexdigest().upper()}})
        if self.path.rstrip('/') == '/tx':
            raw = self.raw_body().decode()
            tx = transaction(bytes.fromhex(raw))
            for outpoint, _ in tx['inputs']:
                spent = (outpoint[:32][::-1].hex(), int.from_bytes(outpoint[32:], 'little'))
                gone = [c for c in s['coins'] if (c['txid'], c['vout']) == spent]
                s['coins'] = [c for c in s['coins'] if (c['txid'], c['vout']) != spent]
                s['spent'].setdefault(tx['txid'], []).extend(gone)
            s['coins'] += [{'txid': tx['txid'], 'vout': n, 'value': value, 'script': script.hex(), 'height': None}
                           for n, (value, script) in enumerate(tx['outputs'])]
            s['sent'].append(raw)
            return self.text(tx['txid'])
        self.send_error(404, self.path)


def mine(state, blocks=1):
    """The next `blocks` blocks, the first confirming what Bitcoin holds
    unconfirmed."""
    for _ in range(blocks):
        state['tip'] += 1
        for coin in state['coins']:
            if coin['height'] is None:
                coin['height'] = state['tip']
                state['confirmed'][coin['txid']] = state['tip']


def connect(spectra, url):
    spectra.run('endpoints', 'add', '--chain', 'bitcoin', '--api', 'esplora',
                '--capabilities', 'balance,history,utxo,fee,broadcast,verification', url)
    spectra.run('endpoints', 'add', '--chain', 'bitcoin', '--api', 'unisat-open-api',
                '--capabilities', 'verification,ordinals', f'{url}/ordinals')
    spectra.run('endpoints', 'add', '--chain', 'babylon', '--api', 'cosmos-rest',
                '--capabilities', 'balance,fee,broadcast,verification,staking', f'{url}/babylon')
    for chain in ('bitcoin', 'babylon'):
        spectra.run('endpoints', 'custom-only', '--chain', chain, 'true')


def staged(spectra, *build):
    """Built, then signed in another process: the signed artifact."""
    built = spectra.run('staking', 'build', 'Bitcoin', *build)['artifact']
    return spectra.run('send', 'sign', built['id'], '--review-digest', built['review_digest'])['artifact']


if __name__ == '__main__':
    with serve(Node, tip=900, coins=[], sent=[], spent={}, confirmed={}, owner='', sequence=3, registered=[],
               delegation=None, status=None, signatures=[]) as node, scratch('babylon-staking') as directory:
        s, url = node.state, node.url
        spectra = Spectra(directory, SPECTRA_SEED=ABANDON)
        spectra.run('wallet', 'import', '--chain', 'bitcoin', '--name', 'Bitcoin', '--no-password')
        babylon = spectra.run('wallet', 'import', '--chain', 'babylon', '--name', 'Babylon',
                              '--no-password')['wallet']['address']
        connect(spectra, url)
        s['owner'] = spectra.run('wallet', 'show', 'Bitcoin')['wallet']['address']
        txid, vout, value = FUNDING
        s['coins'].append({'txid': txid, 'vout': vout, 'value': value, 'script': segwit_script(s['owner']),
                           'height': 800})
        [validator] = spectra.run('staking', 'validators', '--chain', 'bitcoin')['validators']
        assert validator['identifier'] == PROVIDER, validator

        # A stake names the Babylon Genesis wallet that registers it.
        stake = ('--action', 'stake', '--validator', PROVIDER, '--amount', '0.005')
        refused = spectra.fail('staking', 'build', 'Bitcoin', *stake, code=REJECTED)
        assert 'Babylon Genesis wallet' in refused['error'], refused
        signed = staged(spectra, *stake, '--registration-wallet', 'Babylon')
        terms = signed['review']['staking']['bitcoin_stake']
        assert (terms['staking_blocks'], terms['unbonding_blocks'], terms['registration_address']) == (
            STAKING_BLOCKS, UNBONDING, babylon), terms
        assert not s['sent'] and not s['registered'], 'signing sends nothing'

        # Its broadcast registers it on Babylon and waits for the committee;
        # the transaction then sent is the one Babylon holds.
        broadcast = ('send', 'broadcast-signed', signed['id'], '--endpoint', url, '--yes')
        waiting = spectra.fail(*broadcast, code=REJECTED)
        assert "took the stake's registration" in waiting['error'], waiting
        msg = s['delegation']
        assert (msg[1].decode(), msg[4], msg[6]) == (babylon, [bytes.fromhex(PROVIDER)], STAKE), msg
        pending = spectra.fail(*broadcast, code=REJECTED)
        assert 'has not signed the stake yet' in pending['error'], pending
        assert len(s['registered']) == 1 and not s['sent']
        digest = unbonding_digest(msg)
        s['signatures'] = [(x_only(member), sign(member, digest)) for member in COMMITTEE[:QUORUM]]
        s['status'] = 'VERIFIED'
        spectra.run(*broadcast)
        [raw] = s['sent']
        staked = transaction(bytes.fromhex(raw))
        assert staked['stripped'] == msg[7] and staked['txid'] == signed['transaction_hash'], staked
        assert staked['outputs'][0][0] == STAKE

        [position] = spectra.run('staking', 'positions', 'Bitcoin')['positions']
        assert (position['id'], position['status']) == (staked['txid'], 'activating'), position
        mine(s)
        s['status'] = 'ACTIVE'
        [position] = spectra.run('staking', 'positions', 'Bitcoin')['positions']
        assert (position['status'], position['available_actions']) == ('active', ['unstake']), position

        # A data directory restored from the phrase finds the stake in the
        # wallet's history.
        restored = spectra / 'restored'
        restored.run('wallet', 'import', '--chain', 'bitcoin', '--name', 'Bitcoin', '--no-password')
        connect(restored, url)
        assert restored.run('staking', 'positions', 'Bitcoin')['positions'] == []
        restored.run('history', 'Bitcoin', '--save')
        [found] = restored.run('staking', 'positions', 'Bitcoin')['positions']
        assert (found['id'], found['available_actions']) == (staked['txid'], ['unstake']), found

        # Unbonded with the committee's quorum: the transaction Babylon
        # holds, signed by the staker over the same sighash.
        unbond = staged(spectra, '--action', 'unstake', '--position', staked['txid'])
        spectra.run('send', 'broadcast-signed', unbond['id'], '--endpoint', url, '--yes')
        unbonding = transaction(bytes.fromhex(s['sent'][-1]))
        assert unbonding['stripped'] == msg[12], unbonding
        *signatures, script, control = unbonding['witnesses'][0]
        # Under the unspendable internal key, two branches deep.
        assert script == unbonding_leaf(msg[3]), script.hex()
        assert control[0] == 0xc0 and control[1:33] == bytes.fromhex(NUMS) and len(control) == 97, control.hex()
        committee = sorted((x_only(member) for member in COMMITTEE), reverse=True)
        assert [len(sig) for sig in signatures] == [64 if key in dict(s['signatures']) else 0
                                                    for key in committee] + [64], signatures
        for key, sig in zip(committee + [msg[3]], signatures):
            assert not sig or verifies(key, digest, sig), key.hex()
        mine(s)
        s['status'] = 'UNBONDED'
        early = spectra.fail('staking', 'build', 'Bitcoin', '--action', 'withdraw', '--position', staked['txid'],
                             code=REJECTED)
        assert 'unlocks at block' in early['error'], early

        # Withdrawn once the unbonding has passed, to the wallet.
        mine(s, UNBONDING)
        [position] = spectra.run('staking', 'positions', 'Bitcoin')['positions']
        assert (position['status'], position['available_actions']) == ('withdrawable', ['withdraw']), position
        withdraw = staged(spectra, '--action', 'withdraw', '--position', staked['txid'])
        spectra.run('send', 'broadcast-signed', withdraw['id'], '--endpoint', url, '--yes')
        withdrawal = transaction(bytes.fromhex(s['sent'][-1]))
        [(outpoint, sequence)] = withdrawal['inputs']
        assert outpoint[:32][::-1].hex() == unbonding['txid'] and int.from_bytes(sequence, 'little') == UNBONDING
        assert [script.hex() for _, script in withdrawal['outputs']] == [segwit_script(s['owner'])]
        mine(s)
        assert spectra.run('staking', 'positions', 'Bitcoin')['positions'] == []
        assert len(s['registered']) == 1 and len(s['sent']) == 3
    print('Babylon staking: registered on Babylon before Bitcoin, held for the committee, found again from '
          'history, unbonded with its quorum and withdrawn once the unbonding passed')
