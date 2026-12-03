#!/usr/bin/env python3
"""Cardano staking against a loopback Koios, each step a process of its own:
a phrase wallet's first delegation registers its stake key, is signed in
another process without being submitted, and is broadcast once as signed;
the key then stands as a position whose rewards cannot be claimed, the exit
code says, until its vote is delegated; once it is, the rewards are
withdrawn whole. Certificates, witnesses, refusals and revalidation are
tested in core."""
from harness import ABANDON, Handler, Spectra, checked, fixture, scratch, serve

vectors = fixture('cardano-staking.json')
SENDER, STAKE, POOL = vectors['sender'], vectors['stake_address'], vectors['pool']
PARAMS = dict(epoch_no=660, min_fee_a=44, min_fee_b=155381, coins_per_utxo_size='4310', max_tx_size=16384,
              max_val_size=5000, key_deposit='2000000')
REWARDS = 1500000


class Node(Handler):
    def do_GET(self):
        if self.path.endswith('/epoch_params?order=epoch_no.desc&limit=1'):
            return self.reply([PARAMS])
        if self.path.endswith('/genesis'):
            return self.reply([dict(networkmagic='764824073', networkid='Mainnet')])
        assert self.path.endswith('/tip'), self.path
        self.reply([dict(abs_slot=0)])

    def do_POST(self):
        s = self.state
        if self.path.endswith('/submittx'):
            s['submitted'].append(self.raw_body().hex())
            # The submission lands: its change is the wallet's one output,
            # and the chain applies what it certified.
            s['utxo'] = f'{len(s["submitted"]):02x}' * 32
            s['account'].update(s.pop('lands'))
            return self.reply('ab' * 32, 202)
        request, path = self.body(), self.path.split('?')[0]
        if path.endswith('/account_addresses'):
            return self.reply([])
        if path.endswith('/address_utxos'):
            assert request['_addresses'] == [SENDER], request
            return self.reply([dict(address=SENDER, tx_hash=s['utxo'], tx_index=0, value='10000000',
                                    is_spent=False, asset_list=[])])
        if path.endswith('/account_info'):
            assert request['_stake_addresses'] == [STAKE], request
            account = s['account']
            if not account:
                return self.reply([])
            return self.reply([dict(stake_address=STAKE, status='registered', total_balance='11500000',
                                    rewards_available=str(REWARDS), deposit='2000000',
                                    delegated_pool=account.get('pool'), delegated_drep=account.get('drep'))])
        if path.endswith('/pool_info'):
            return self.reply([dict(pool_id_bech32=request['_pool_bech32_ids'][0], pool_status='registered',
                                    retiring_epoch=None)])
        assert path.endswith('/drep_info'), self.path
        self.reply([dict(drep_id=request['_drep_ids'][0], drep_status='registered')])


def staged(run, endpoint, submitted, *build, lands):
    """Build, sign in another process, and broadcast once as signed: the
    signed artifact. What the chain then applies is `lands`."""
    prepared = run('staking', 'build', 'Cardano', *build)['artifact']
    signed = run('send', 'sign', prepared['id'], '--review-digest', prepared['review_digest'],
                 '--endpoint', endpoint)['artifact']
    before = len(submitted)
    assert signed['transaction_hash'] and len(submitted) == before, signed
    node.state['lands'] = lands
    run('send', 'broadcast-signed', signed['id'], '--endpoint', endpoint, '--yes')
    assert submitted[before:] == [signed['signed_payload']], submitted
    return prepared


if __name__ == '__main__':
    with serve(Node, submitted=[], utxo='11' * 32, account={}) as node, scratch('cardano-staking') as directory:
        submitted, endpoint = node.state['submitted'], node.url
        run = checked(Spectra(directory, SPECTRA_SEED=ABANDON), [])
        run('wallet', 'import', '--chain', 'cardano', '--name', 'Cardano', '--no-password')
        run('endpoints', 'add', '--chain', 'cardano', '--api', 'koios',
            '--capabilities', 'staking,utxo,fee,verification,broadcast', endpoint)
        run('endpoints', 'custom-only', '--chain', 'cardano', 'true')
        assert run('staking', 'positions', 'Cardano')['positions'] == []
        stake = staged(run, endpoint, submitted, '--action', 'stake', '--validator', POOL,
                       lands=dict(pool=POOL))
        assert stake['review']['staking']['refundable_deposit'] == '2', stake['review']
        [position] = run('staking', 'positions', 'Cardano')['positions']
        assert (position['id'], position['validator_identifier'], position['status']) == (STAKE, POOL, 'active')
        assert position['available_actions'] == ['stake', 'delegateVote'], position
        refused = run('staking', 'build', 'Cardano', '--action', 'claim-rewards', success=False)
        assert "Delegate the stake key's vote" in refused['error'], refused
        staged(run, endpoint, submitted, '--action', 'delegate-vote', '--validator', 'drep_always_abstain',
               lands=dict(drep='drep_always_abstain'))
        [position] = run('staking', 'positions', 'Cardano')['positions']
        assert position['vote_delegate_identifier'] == 'drep_always_abstain', position
        claim = staged(run, endpoint, submitted, '--action', 'claim-rewards', lands={})
        assert claim['amount'] == '1.5', claim
        assert len(submitted) == 3, submitted
        print('Cardano staking: stake key registered and delegated, vote delegated, rewards claimed, '
              'each broadcast once as signed')
