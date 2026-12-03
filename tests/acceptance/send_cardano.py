#!/usr/bin/env python3
"""Cardano staged send against a loopback Koios, across processes: a phrase
wallet's balance covers every address of its account it has used, and an
ADA payment larger than any one of them, with a memo, is built from two,
signed for each in another process without being submitted, and broadcast
once, exactly as signed, its memo the CIP-20 message it carries. An address
that names the account's stake key under another payment key is neither
counted nor spent. Inputs, witnesses, tokens, expiry, the gap
and the network check are tested in core."""
from harness import Handler, Spectra, fixture, scratch, serve

vectors = fixture('cardano-account.json')
MEMO = fixture('cardano-memo.json')['transfers'][0]
ACCOUNT = vectors['accounts'][0]
ADDRESSES = {(a['role'], a['index']): a['address'] for a in ACCOUNT['addresses']}
OWN, OTHER, FRANKEN = ADDRESSES[(0, 0)], ADDRESSES[(1, 3)], vectors['franken']
RECIPIENT = vectors['accounts'][1]['addresses'][0]['address']
PARAMS = [dict(epoch_no=660, min_fee_a=44, min_fee_b=155381, coins_per_utxo_size='4310', max_tx_size=16384,
               max_val_size=5000)]
HELD = {OWN: ('00' * 32, '1170000'), OTHER: ('01' * 32, '3000000'), FRANKEN: ('02' * 32, '9000000')}


class Node(Handler):
    def do_GET(self):
        if self.path.endswith('/epoch_params?order=epoch_no.desc&limit=1'):
            return self.reply(PARAMS)
        if self.path.endswith('/genesis'):
            return self.reply([dict(networkmagic='764824073', networkid='Mainnet')])
        assert self.path.endswith('/tip'), self.path
        self.reply([dict(abs_slot=0)])

    def do_POST(self):
        if self.path.endswith('/submittx'):
            self.state['submitted'].append(self.raw_body().hex())
            return self.reply('ab' * 32, 202)
        request, path = self.body(), self.path.split('?')[0]
        if path.endswith('/account_addresses'):
            assert request['_stake_addresses'] == [ACCOUNT['stake_address']], request
            return self.reply([dict(stake_address=ACCOUNT['stake_address'], addresses=[OWN, FRANKEN, OTHER])])
        self.state['asked'].append(request['_addresses'])
        if path.endswith('/address_info'):
            return self.reply([dict(address=a, balance=HELD[a][1]) for a in request['_addresses']])
        assert path.endswith('/address_utxos') and request['_extended'] is True, self.path
        self.reply([dict(address=a, tx_hash=HELD[a][0], tx_index=0, value=HELD[a][1], is_spent=False,
                         asset_list=[]) for a in request['_addresses']])


if __name__ == '__main__':
    with serve(Node, submitted=[], asked=[]) as node, scratch('cardano') as directory:
        submitted, endpoint = node.state['submitted'], node.url
        spectra = Spectra(directory, SPECTRA_SEED=vectors['phrase'], SPECTRA_PASSWORD='cardano-test-password')
        spectra.run('wallet', 'import', '--chain', 'cardano', '--name', 'Cardano', '--no-password')
        spectra.run('endpoints', 'add', '--chain', 'cardano', '--api', 'koios',
                    '--capabilities', 'balance,utxo,fee,verification,broadcast', endpoint)
        spectra.run('endpoints', 'custom-only', '--chain', 'cardano', 'true')
        assert spectra.run('balance', 'Cardano')['amount'] == '4.17'
        prepared = spectra.run('send', 'build', 'Cardano', '--to', RECIPIENT, '--amount', '3.5',
                               '--memo-text', MEMO['memo'], '--endpoint', endpoint)['artifact']
        signed = spectra.run('send', 'sign', prepared['id'], '--review-digest', prepared['review_digest'],
                             '--endpoint', endpoint)['artifact']
        assert signed['transaction_hash'] and not submitted, signed
        assert signed['signed_payload'].endswith(MEMO['auxiliary_data']), signed
        assert spectra.run('send', 'inspect', signed['id'])['artifact'] == signed
        spectra.run('send', 'broadcast-signed', signed['id'], '--endpoint', endpoint, '--yes')
        assert submitted == [signed['signed_payload']], submitted
        asked = node.state['asked']
        assert asked and all(addresses == [OWN, OTHER] for addresses in asked), asked
        print('Cardano staged send: an account read and spent across two of its addresses, signed for each, '
              'broadcast once as signed')
