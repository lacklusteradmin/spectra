#!/usr/bin/env python3
"""CIP-113 programmable tokens against a loopback Koios, across processes: a
token received at a phrase wallet's smart wallet is listed and refreshed under
the CIP-113 standard, shows in history, its issuer's terms are read from the
registry, a send of it is refused, and the phrase restored into a fresh data
directory finds it again. A policy the registry does not list is neither
listed nor given terms. Smart wallet addresses, registry checks and history
rows are tested in core."""
from harness import Handler, Spectra, fixture, scratch, serve

vectors = fixture('cip113.json')
PHRASE = vectors['phrase']
OWNER, SMART = vectors['phrase_vectors'][0]['address'], vectors['phrase_vectors'][0]['smart_wallet']
NODE = vectors['registry_nodes'][0]
POLICY, UNLISTED = NODE['key'], 'ab' * 28
TOKEN = f'{POLICY}.5257'
REGISTRY_POLICY = '484e733d122af44e6101988bcc47ed261a7af5c43c797e89d60e3075'
REGISTRY = 'addr1w9yyuueazg40gnnpqxvghnz8a5np57h4cs78jl5f6c8rqagga85v8'
SENDER = 'addr1qx2kd28nq8ac5prwg32hhvudlwggpgfp8utlyqxu6wqgz62f79qsdmm5dsknt9ecr5w468r9ey0fxwkdrwh08ly3tu9sy0f4qd'
RECEIVED = '5a' * 32


def asset(policy, name, quantity):
    return dict(policy_id=policy, asset_name=name, quantity=quantity)


HELD = [asset(POLICY, '5257', '995'), asset(UNLISTED, '', '7')]


class Node(Handler):
    def do_GET(self):
        if self.path.endswith('/genesis'):
            return self.reply([dict(networkmagic='764824073', networkid='Mainnet')])
        if self.path.endswith('/tip'):
            return self.reply([dict(abs_slot=0, block_no=1)])
        raise AssertionError(self.path)

    def do_POST(self):
        request, path = self.body(), self.path.split('?')[0]
        if path.endswith('/account_addresses'):
            return self.reply([])
        if path.endswith('/address_info'):
            return self.reply([dict(address=a, balance='2000000') for a in request['_addresses']])
        if path.endswith('/address_utxos'):
            [address] = request['_addresses']
            self.state['listed'].add(address)
            if address == SMART:
                return self.reply([dict(address=SMART, tx_hash=RECEIVED, tx_index=0, value='1500000', is_spent=False,
                                        asset_list=HELD)])
            assert address == OWNER, address
            return self.reply([dict(address=OWNER, tx_hash='11' * 32, tx_index=0, value='2000000', is_spent=False,
                                    asset_list=[])])
        if path.endswith('/asset_utxos'):
            assert request['_extended'] is True, request
            asked = {name for policy, name in request['_asset_list'] if policy == REGISTRY_POLICY}
            assert asked and asked <= {POLICY, UNLISTED}, request
            return self.reply([dict(tx_hash='8e' * 32, tx_index=2, address=REGISTRY, value='2030010',
                                    asset_list=[asset(REGISTRY_POLICY, POLICY, '1')],
                                    inline_datum=dict(bytes=NODE['datum']))] if POLICY in asked else [])
        if path.endswith('/asset_info'):
            return self.reply([])
        if path.endswith('/address_txs'):
            assert sorted(request['_addresses']) == sorted([OWNER, SMART]), request
            return self.reply([dict(tx_hash=RECEIVED, block_height=7, block_time=1_700_000_000)])
        if path.endswith('/tx_info'):
            return self.reply([dict(
                tx_hash=RECEIVED, block_height=7, tx_timestamp=1_700_000_000, fee='300000',
                inputs=[dict(payment_addr=dict(bech32=SENDER), value='9000000', asset_list=HELD)],
                outputs=[dict(payment_addr=dict(bech32=SMART), value='1500000', asset_list=HELD),
                         dict(payment_addr=dict(bech32=SENDER), value='7200000', asset_list=[])])])
        raise AssertionError(self.path)


def restore(spectra, endpoint):
    spectra.run('wallet', 'import', '--chain', 'cardano', '--name', 'Cardano', '--no-password')
    spectra.run('endpoints', 'add', '--chain', 'cardano', '--api', 'koios', '--capabilities',
                'balance,utxo,history,fee,verification,broadcast,token-balance,token-discovery', endpoint)
    spectra.run('endpoints', 'custom-only', '--chain', 'cardano', 'true')


def held(spectra):
    return {token['contract']: (token['standard'], token['balance'])
            for token in spectra.run('wallet', 'held-tokens', 'Cardano')['tokens']}


if __name__ == '__main__':
    with serve(Node, listed=set()) as node, scratch('cip113') as directory:
        endpoint = node.url
        spectra = Spectra(directory, SPECTRA_SEED=PHRASE)
        restore(spectra, endpoint)

        # Received at the smart wallet: listed under its standard, the
        # unlisted policy beside it left out.
        assert held(spectra) == {TOKEN: ('CIP-113', '995')}, held(spectra)
        assert node.state['listed'] == {OWNER, SMART}, node.state['listed']

        # Tracked, it refreshes from the smart wallet.
        spectra.run('token', 'add', '--chain', 'cardano', '--standard', 'CIP-113', '--symbol', 'RWA',
                    '--name', 'RWA test', '--contract', TOKEN, '--decimals', '0')
        spectra.run('refresh', '--wallet', 'Cardano')
        stored = {group['identity']['contractAddress']: (group['identity']['tokenStandard'], group['totalAmount'])
                  for group in spectra.run('portfolio', 'stored')['groups']}
        assert stored[TOKEN] == ('CIP-113', '995'), stored

        # Its arrival is a row of its own; the smart wallet's ADA is not.
        rows = spectra.run('history', 'Cardano')['transactions']
        assert [(row['kind'], row['amount'], row['symbol']) for row in rows] == [('receive', '995', TOKEN)], rows

        # Its issuer's terms come from the registry node; an unlisted policy has none.
        terms = spectra.run('token', 'terms', '--chain', 'cardano', '--contract', TOKEN)['terms']
        assert terms == [
            "Its issuer's script decides every transfer of it.",
            'That script also reads state its issuer keeps and can change.',
            "Its issuer's script can move or remove it from any holder without the holder's signature.",
        ], terms
        unlisted = spectra.fail('token', 'terms', '--chain', 'cardano', '--contract', UNLISTED)
        assert 'does not list' in str(unlisted), unlisted

        # No transfer of it is built.
        refused = spectra.fail('send', 'build', 'Cardano', '--to', SENDER, '--contract', TOKEN,
                               '--amount', '1', '--endpoint', endpoint)
        assert 'Sending CIP-113 tokens is not supported on Cardano.' in str(refused), refused

        # The phrase restored elsewhere finds it again.
        restored = spectra / 'restored'
        restore(restored, endpoint)
        assert held(restored) == {TOKEN: ('CIP-113', '995')}, held(restored)
        print('CIP-113: received, listed, refreshed, in history, terms read, send refused, restored')
