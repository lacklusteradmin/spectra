#!/usr/bin/env python3
"""Cardano NFTs against a loopback Koios, each step a process of its own:
a phrase wallet lists the CIP-25 and CIP-68 assets it holds apart from its
tokens, and one is sent as a native-asset transfer, signed in another
process without being submitted and broadcast once as signed. The
metadata, the transfer's output, refusals and tampering are tested in core;
the transfer's encoding against the Emurgo serialization library's."""
from harness import ABANDON, Handler, Spectra, fixture, scratch, serve

SENDER = fixture('cardano-staking.json')['sender']
RECIPIENT = fixture('cardano-account.json')['accounts'][1]['addresses'][0]['address']
SPACEBUDZ, SPACEBUD = 'd5e6bf0500378d4f0da4e8dde6becec7621cd8cbf5cbb9b87013d4cc', '537061636542756430'
HANDLES, HANDLE = 'f0ff48bbb7bbe9d59a40f1ce90e9e9d0ff5002ec48f232b49ca0fb9a', '000de1402d2d302d2d'
TOKEN = 'a' * 56
PARAMS = dict(epoch_no=660, min_fee_a=44, min_fee_b=155381, coins_per_utxo_size='4310', max_tx_size=16384,
              max_val_size=5000)
# What Koios says of each asset (asset_info, 2026-12-02): SpaceBud #0 under
# label 721, the handle `$--0--` by its label 222 reference datum, and a
# token of which a million exist.
INFO = {
    (SPACEBUDZ, SPACEBUD): dict(total_supply='1', minting_tx_metadata={'721': {SPACEBUDZ: {'SpaceBud0': dict(
        name='SpaceBud #0', image='ipfs://QmNyHUZxfRxGpwg9QSbe3cMDkaT8so17TRvzXpNio5gbGf')}}}),
    (HANDLES, HANDLE): dict(total_supply='1', cip68_metadata={'222': dict(constructor=0, fields=[
        dict(map=[dict(k=dict(bytes='6e616d65'), v=dict(bytes='242d2d302d2d'))]), dict(int=1)])}),
    (TOKEN, '01'): dict(total_supply='1000000'),
}


def asset(policy, name, quantity):
    return dict(policy_id=policy, asset_name=name, quantity=quantity)


class Node(Handler):
    def do_GET(self):
        if self.path.endswith('/epoch_params?order=epoch_no.desc&limit=1'):
            return self.reply([PARAMS])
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
            return self.reply([])
        if path.endswith('/asset_utxos'):
            # No policy the wallet holds is a CIP-113 programmable token's.
            return self.reply([])
        if path.endswith('/asset_info'):
            return self.reply([dict(policy_id=policy, asset_name=name, **INFO[(policy, name)])
                               for policy, name in request['_asset_list']])
        assert path.endswith('/address_utxos'), self.path
        # The wallet's address holds the NFTs and the token; its CIP-113
        # smart wallet holds nothing.
        self.reply([dict(address=SENDER, tx_hash='11' * 32, tx_index=0, value='5000000', is_spent=False,
                         asset_list=[asset(SPACEBUDZ, SPACEBUD, '1'), asset(HANDLES, HANDLE, '1'),
                                     asset(TOKEN, '01', '1000')])]
                   if request['_addresses'] == [SENDER] else [])


if __name__ == '__main__':
    with serve(Node, submitted=[]) as node, scratch('nfts-cardano') as directory:
        submitted, endpoint = node.state['submitted'], node.url
        spectra = Spectra(directory, SPECTRA_SEED=ABANDON)
        imported = spectra.run('wallet', 'import', '--chain', 'cardano', '--name', 'Cardano', '--no-password')
        assert imported['wallet']['address'] == SENDER, imported
        spectra.run('endpoints', 'add', '--chain', 'cardano', '--api', 'koios', '--capabilities',
                    'balance,utxo,fee,verification,broadcast,token-discovery,token-balance', endpoint)
        spectra.run('endpoints', 'custom-only', '--chain', 'cardano', 'true')
        listed = spectra.run('wallet', 'nfts', 'Cardano')['nfts']
        assert [(n['standard'], n['contract'], n['tokenId'], n['name']) for n in listed['nfts']] == [
            ('CIP-25', SPACEBUDZ, SPACEBUD, 'SpaceBud #0'), ('CIP-68', HANDLES, HANDLE, '$--0--')], listed
        built = spectra.run('wallet', 'send-nft', 'Cardano', '--contract', HANDLES, '--token-id', HANDLE,
                            '--to', RECIPIENT)['artifact']
        assert (built['recipient'], built['asset'], built['amount']) == (RECIPIENT, f'{HANDLES}.{HANDLE}', '1')
        signed = spectra.run('send', 'sign', built['id'], '--review-digest', built['review_digest'],
                             '--endpoint', endpoint)['artifact']
        assert signed['transaction_hash'] and not submitted, signed
        spectra.run('send', 'broadcast-signed', signed['id'], '--endpoint', endpoint, '--yes')
        assert submitted == [signed['signed_payload']], submitted
        assert HANDLE in signed['signed_payload'], signed['signed_payload']
        print('Cardano NFTs: CIP-25 and CIP-68 listed apart from tokens, one sent and broadcast once as signed')
