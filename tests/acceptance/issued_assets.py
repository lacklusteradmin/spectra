#!/usr/bin/env python3
"""XRP Ledger issued currencies and Stellar credit assets, against loopback
nodes: on each network a trust line is opened, paid through and removed,
each staged transaction signed, broadcast once and recorded in history by
what it did. The rules themselves — trust lines, issuer fees, balances by
issuer, the signed bytes — are tested in core."""
import json
import sqlite3

from harness import Handler, Spectra, fixture, scratch, serve

ASSETS = fixture('issued-assets.json')
XRPL, STELLAR = ASSETS['xrpl'], ASSETS['stellar']
ISSUER = XRPL['issuer']
DESTINATION = 'rPT1Sjq2YGrBMTttX4GZHjKu9dyfzbpAYe'
SOLO = '534F4C4F00000000000000000000000000000000'


def xrp_line(peer, balance, currency='USD'):
    return {'account': peer, 'balance': balance, 'currency': currency, 'limit': '1000', 'limit_peer': '0'}


class Node(Handler):
    """An XRPL JSON-RPC node under /xrpl and a Horizon under /horizon."""

    def do_GET(self):
        path = self.path.removeprefix('/horizon').split('?')[0]
        if path in ('', '/'):
            return self.reply({'network_passphrase': STELLAR['network_passphrase']})
        if path == '/ledgers':
            return self.reply({'_embedded': {'records': [{'sequence': 1000, 'base_reserve_in_stroops': 5_000_000}]}})
        if path == '/fee_stats':
            return self.reply({'fee_charged': {'mode': '100'}})
        if path.startswith('/accounts/'):
            account = self.state['stellar'].get(path.split('/')[2])
            return self.reply(account) if account else self.reply({'status': 404}, 404)
        raise AssertionError(self.path)

    def do_POST(self):
        if self.path.startswith('/horizon/transactions'):
            envelope = self.horizon_submission()
            if envelope is not None:
                self.state['submitted'].append(envelope)
                self.reply({'hash': 'cc' * 32})
            return
        body = self.body()
        method, params, state = body['method'], (body.get('params') or [{}])[0], self.state
        if method == 'server_info':
            result = {'info': {'network_id': 0}}
        elif method == 'server_state':
            result = {'state': {'validated_ledger': {'seq': 1000, 'reserve_base': 1_000_000, 'reserve_inc': 200_000}}}
        elif method == 'fee':
            result = {'drops': {'open_ledger_fee': '12'}}
        elif method == 'account_info':
            root = state['roots'].get(params['account'])
            result = ({'account_data': root, 'ledger_current_index': 1001} if root
                      else {'error': 'actNotFound', 'status': 'error'})
        elif method == 'account_lines':
            account, peer = params['account'], params.get('peer')
            if account not in state['roots']:
                result = {'error': 'actNotFound', 'status': 'error'}
            else:
                lines = [line for line in state['lines'].get(account, []) if peer in (None, line['account'])]
                result = {'account': account, 'lines': lines}
        elif method == 'submit':
            state['submitted'].append(params['tx_blob'])
            result = {'engine_result': 'tesSUCCESS', 'accepted': True, 'tx_json': {'hash': 'AB' * 32}}
        else:
            raise AssertionError(body)
        self.reply({'result': result})


class IssuedAssets:
    """One scenario's loopback node and data directory."""

    def __init__(self, node, directory):
        self.state, self.base = node.state, node.url
        self.submitted = node.state['submitted']
        self.spectra = Spectra(directory)

    def endpoint(self, chain, api, path):
        self.spectra.run('endpoints', 'add', '--chain', chain, '--api', api, '--capabilities',
                         'balance,history,fee,broadcast,verification,token-balance', self.base + path)
        self.spectra.run('endpoints', 'custom-only', '--chain', chain, 'true')

    def history_kinds(self):
        with sqlite3.connect(self.spectra.directory / 'spectra.sqlite') as db:
            return sorted(json.loads(row[0])['kind'] for row in db.execute('SELECT payload FROM history_records'))

    def sign_and_broadcast(self, artifact, path):
        """Signs the reviewed transaction and broadcasts it: the node receives
        exactly the signed bytes, once."""
        before = len(self.submitted)
        signed = self.spectra.sign_and_broadcast(artifact, self.base + path)
        assert self.submitted[before:] == [signed['signed_payload']], self.submitted

    def xrpl_trust_pay_and_remove(self):
        holder = XRPL['account']
        self.state.update({
            'roots': {
                holder: {'Balance': '50000000', 'Sequence': 9, 'OwnerCount': 1, 'Flags': 0},
                ISSUER: {'Balance': '100000000', 'Sequence': 1, 'OwnerCount': 9, 'Flags': 0},
                DESTINATION: {'Balance': '30000000', 'Sequence': 1, 'OwnerCount': 1, 'Flags': 0},
            },
            'lines': {holder: [], DESTINATION: [xrp_line(ISSUER, '10')]},
        })
        self.spectra.run('wallet', 'import', '--chain', 'xrp', '--name', 'XRP', '--no-password',
                         '--private-key-env', 'XRP_KEY', env={'XRP_KEY': XRPL['key']})
        self.endpoint('xrp', 'xrpl-json-rpc', '/xrpl')
        usd = f'USD.{ISSUER}'

        trust = self.spectra.run('wallet', 'trust', 'XRP', '--asset', usd)['artifact']
        self.sign_and_broadcast(trust, '/xrpl')
        self.state['lines'][holder] = [xrp_line(ISSUER, '150'), xrp_line(ISSUER, '0', SOLO)]
        self.state['roots'][holder]['Sequence'] = 10
        payment = self.spectra.run('send', 'build', 'XRP', '--to', DESTINATION,
                                   '--contract', usd, '--amount', '123.456')['artifact']
        self.sign_and_broadcast(payment, '/xrpl')
        self.state['roots'][holder]['Sequence'] = 11
        removal = self.spectra.run('wallet', 'untrust', 'XRP', '--asset', f'{SOLO}.{ISSUER}')['artifact']
        self.sign_and_broadcast(removal, '/xrpl')
        assert self.history_kinds() == ['removeTrustLine', 'send', 'trustAsset'], self.history_kinds()

    def stellar_trust_pay_and_remove(self):
        source, issuer = STELLAR['source'], STELLAR['issuer']
        usdc = f'USDC:{issuer}'

        def line(code, balance):
            return {'balance': balance, 'limit': '922337203685.4775807', 'buying_liabilities': '0.0000000',
                    'selling_liabilities': '0.0000000', 'is_authorized': True,
                    'asset_type': 'credit_alphanum4' if len(code) <= 4 else 'credit_alphanum12',
                    'asset_code': code, 'asset_issuer': issuer}

        def account(sequence, lines):
            return {'balances': [*lines, {'balance': '100.0000000', 'asset_type': 'native',
                                          'buying_liabilities': '0.0000000', 'selling_liabilities': '0.0000000'}],
                    'sequence': str(sequence), 'subentry_count': len(lines), 'num_sponsoring': 0, 'num_sponsored': 0}

        self.state['stellar'] = {
            source: account(123456789014, []),
            issuer: account(1, []),
            STELLAR['destination']: account(1, [line('USDC', '0.0000000')]),
        }
        self.spectra.run('wallet', 'import', '--chain', 'stellar-testnet', '--name', 'XLM', '--no-password',
                         '--private-key-env', 'XLM_KEY', env={'XLM_KEY': STELLAR['seed']})
        self.endpoint('stellar-testnet', 'horizon', '/horizon')

        trust = self.spectra.run('wallet', 'trust', 'XLM', '--asset', usdc)['artifact']
        self.sign_and_broadcast(trust, '/horizon')
        self.state['stellar'][source] = account(123456789015, [line('USDC', '100.0000000'),
                                                                line('LONGASSET12', '0.0000000')])
        payment = self.spectra.run('send', 'build', 'XLM', '--to', STELLAR['destination'],
                                   '--contract', usdc, '--amount', '12.3456789')['artifact']
        self.sign_and_broadcast(payment, '/horizon')
        self.state['stellar'][source]['sequence'] = '123456789016'
        removal = self.spectra.run('wallet', 'untrust', 'XLM', '--asset', f'LONGASSET12:{issuer}')['artifact']
        self.sign_and_broadcast(removal, '/horizon')
        assert self.history_kinds() == ['removeTrustLine', 'send', 'trustAsset'], self.history_kinds()


if __name__ == '__main__':
    for scenario in (IssuedAssets.xrpl_trust_pay_and_remove,
                     IssuedAssets.stellar_trust_pay_and_remove):
        with serve(Node, submitted=[]) as node, scratch('issued') as directory:
            scenario(IssuedAssets(node, directory))
        print(scenario.__name__.replace('_', ' '), 'passed', flush=True)
