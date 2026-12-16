#!/usr/bin/env python3
"""Operations a wallet's page builds, each through the stages a send takes,
against loopback nodes and a fresh process per command: closing an XRP
account and merging a Stellar one, deleting a NEAR function-call key,
refunding a NEAR token's storage deposit, merging Sui coin objects and
closing empty Solana token accounts. Each is built, signed, broadcast once
with exactly the signed bytes, and recorded in the wallet's history; a
refused closing stores nothing. What each operation lists, costs and
refuses is tested in core."""
import base64
import json
import sqlite3

from harness import (ABANDON, SUI_GENESIS, Handler, Spectra, b58encode, fixture, scratch, serve, sui_object, sui_objects,
                     sui_simulated)

xrp = fixture('xrp-mnemonic-payment.json')
merge = fixture('account-closing.json')['stellar_account_merge']
XRP_DESTINATION = 'rPT1Sjq2YGrBMTttX4GZHjKu9dyfzbpAYe'
NEAR_CONFIG = fixture('near-staking-fee-protocol86.json')
# near-seed-phrase's key for ABANDON at m/44'/397'/0': the implicit account.
NEAR_IMPLICIT = '5510e2b44cae6eb807e3e0e45d579dda058c274abcba15e5cb84636f5d1ee412'
NEAR_DEPOSIT = 1250000000000000000000
SUI_TOKEN = '0x' + 'aa' * 32 + '::usdc::USDC'


def ed25519(hex_key: str) -> str:
    return 'ed25519:' + b58encode(bytes.fromhex(hex_key))


def stellar_secret(seed: bytes) -> str:
    """A Stellar secret seed's strkey: version 18 << 3, the seed, CRC16-XMODEM."""
    payload = bytes([18 << 3]) + seed
    crc = 0
    for byte in payload:
        crc ^= byte << 8
        for _ in range(8):
            crc = ((crc << 1) ^ 0x1021) & 0xFFFF if crc & 0x8000 else (crc << 1) & 0xFFFF
    return base64.b32encode(payload + crc.to_bytes(2, 'little')).decode().rstrip('=')


class Node(Handler):
    """An XRPL JSON-RPC node under /xrpl, a Horizon under /horizon, NEAR and
    Solana JSON-RPC nodes under /near and /solana, and a Sui GraphQL node
    under /sui."""

    def do_GET(self):
        state = self.state
        path = self.path.removeprefix('/horizon')
        if path == '/' or path == '':
            return self.reply({'network_passphrase': merge['network_passphrase']})
        if path.startswith('/ledgers'):
            return self.reply({'_embedded': {'records': [
                {'sequence': state['ledger'], 'base_reserve_in_stroops': 5_000_000}]}})
        if path.startswith('/fee_stats'):
            return self.reply({'fee_charged': {'mode': '100'}})
        if path.startswith('/accounts/'):
            account = state['stellar_accounts'].get(path.split('/')[2])
            return self.reply(account, 200) if account else self.reply({'status': 404}, 404)
        raise AssertionError(self.path)

    def near(self, call):
        method, params, state = call['method'], call['params'], self.state
        block = {'header': {'hash': b58encode(bytes([2] * 32)), 'height': 100}}
        if method == 'status':
            return {'chain_id': 'mainnet'}
        if method == 'block':
            return block
        if method == 'gas_price':
            return {'gas_price': '100000000'}
        if method == 'EXPERIMENTAL_protocol_config':
            runtime = {**NEAR_CONFIG['runtime_config'], 'storage_amount_per_byte': '10000000000000000000'}
            return {**NEAR_CONFIG, 'runtime_config': runtime, 'transaction_validity_period': 86400}
        if method == 'broadcast_tx_commit':
            self.state['submitted'].append(params[0])
            return {'transaction': {'hash': b58encode(bytes([5] * 32))}}
        assert method == 'query', call
        kind = params['request_type']
        if kind == 'view_access_key_list':
            assert params['account_id'] == state['account'], params
            return {'keys': state['keys']}
        if kind == 'view_access_key':
            entry = next(k for k in state['keys'] if k['public_key'] == params['public_key'])
            return entry['access_key']
        if kind == 'view_account':
            return {'amount': str(10 ** 24), 'locked': '0', 'storage_usage': 500}
        if kind == 'call_function':
            assert json.loads(base64.b64decode(params['args_base64'])) == {'account_id': state['account']}, params
            answer = state['tokens'][params['account_id']][params['method_name']]
            return {'result': list(json.dumps(answer).encode()), 'logs': [], 'block_height': 100}
        raise AssertionError(call)

    def sui(self, request):
        """A Sui GraphQL node: the wallet's SUI coin and three of a token's."""
        operation, variables = request['operationName'], request['variables']
        owner = variables.get('owner')
        coin = lambda n, version, kind, balance: sui_object(
            owner, '0x' + n * 32, version, f'0x2::coin::Coin<{kind}>', {'balance': str(balance)})
        coins = {'0x2::sui::SUI': [coin('33', 7, '0x2::sui::SUI', 4000000)],
                 SUI_TOKEN: [coin(n, version, SUI_TOKEN, 1000000) for n, version in (('66', 10), ('77', 11), ('88', 12))]}
        if operation == 'Chain':
            return {'chainIdentifier': SUI_GENESIS, 'checkpoint': {'sequenceNumber': 100}}
        if operation == 'Objects':
            kind = variables['type'].removeprefix('0x2::coin::Coin<').removesuffix('>')
            return sui_objects(*coins[kind])
        if operation == 'Balance':
            return {'address': {'balance': {'totalBalance': '4000000', 'coinBalance': '4000000'}}}
        if operation == 'Epoch':
            return {'epoch': {'epochId': 10, 'referenceGasPrice': '1000'}}
        if operation == 'Simulate':
            return sui_simulated(True)
        if operation == 'Execute':
            self.state['submitted'].append(variables['transaction'])
            return {'executeTransaction': {'effects': {'digest': 'D1gest', 'status': 'SUCCESS', 'executionError': None}}}
        raise AssertionError(request)

    def solana(self, call):
        method, params, state = call['method'], call.get('params') or [], self.state
        if method == 'getGenesisHash':
            return '5eykt4UsFv8P8NJdTREpY1vzqKqZKvdpKuc147dw2N9d'
        if method == 'getTokenAccountsByOwner':
            assert params[0] == state['owner'], params
            program = params[1]['programId']
            return {'value': [row for row in state['token_accounts'] if row['program'] == program]}
        if method == 'getLatestBlockhash':
            return {'value': {'blockhash': b58encode(bytes([5] * 32)), 'lastValidBlockHeight': 100}}
        if method == 'getFeeForMessage':
            return {'value': 5000}
        if method == 'getBalance':
            return {'value': 1000000}
        if method == 'getMinimumBalanceForRentExemption':
            assert params[0] == 0, params
            return 890880
        if method == 'isBlockhashValid':
            return {'value': True}
        if method == 'sendTransaction':
            self.state['submitted'].append(params[0])
            return b58encode(base64.b64decode(params[0])[1:65])
        raise AssertionError(call)

    def do_POST(self):
        if self.path.startswith('/horizon/transactions'):
            envelope = self.horizon_submission()
            if envelope is not None:
                self.state['submitted'].append(envelope)
                self.reply({'hash': 'cc' * 32})
            return
        body = self.raw_body()
        if self.path.startswith('/solana'):
            call = json.loads(body)
            return self.reply({'jsonrpc': '2.0', 'id': call['id'], 'result': self.solana(call)})
        if self.path.startswith('/sui'):
            return self.reply({'data': self.sui(json.loads(body))})
        if self.path.startswith('/near'):
            call = json.loads(body)
            return self.reply({'jsonrpc': '2.0', 'id': call['id'], 'result': self.near(call)})

        call = json.loads(body)
        method, params = call['method'], (call.get('params') or [{}])[0]
        state = self.state
        if method == 'server_info':
            result = {'info': {'network_id': 0}}
        elif method == 'server_state':
            result = {'state': {'validated_ledger': {
                'seq': state['ledger'], 'reserve_base': 1_000_000, 'reserve_inc': 200_000}}}
        elif method == 'account_info':
            root = state['xrp_accounts'].get(params['account'])
            result = ({'account_data': root, 'ledger_current_index': state['ledger'] + 1} if root
                      else {'error': 'actNotFound', 'status': 'error'})
        elif method == 'account_objects':
            assert params['deletion_blockers_only'] is True, params
            result = {'account_objects': state['blockers']}
        elif method == 'submit':
            self.state['submitted'].append(params['tx_blob'])
            result = {'engine_result': 'tesSUCCESS', 'accepted': True, 'tx_json': {'hash': 'AB' * 32}}
        else:
            raise AssertionError(call)
        self.reply({'result': result})


class WalletOperations:
    """One scenario's loopback node and data directory."""

    def __init__(self, node, directory):
        self.state, self.submitted, self.base = node.state, node.state['submitted'], node.url
        self.directory = directory
        self.spectra = Spectra(directory)

    def endpoint(self, chain, api, path):
        self.spectra.run('endpoints', 'add', '--chain', chain, '--api', api, '--capabilities',
                         'balance,fee,broadcast,verification', self.base + path)
        self.spectra.run('endpoints', 'custom-only', '--chain', chain, 'true')

    def sign_and_broadcast(self, built, path):
        """Sign the reviewed artifact and broadcast it once; its signed payload."""
        return self.spectra.sign_and_broadcast(built, self.base + path)['signed_payload']

    def history(self):
        with sqlite3.connect(self.directory / 'spectra.sqlite') as db:
            return [json.loads(row[0]) for row in db.execute('SELECT payload FROM history_records')]

    def xrp_deletes_the_account_once_nothing_blocks_it(self):
        sender = xrp['transaction']['Account']
        self.state.update(ledger=2_000, xrp_accounts={
            sender: {'Balance': '25000000', 'Sequence': 1_000, 'OwnerCount': 2, 'Flags': 0},
            XRP_DESTINATION: {'Balance': '50000000', 'Sequence': 5, 'OwnerCount': 0, 'Flags': 0},
        }, blockers=[{'LedgerEntryType': 'RippleState'}])
        self.spectra.run('wallet', 'import', '--chain', 'xrp', '--name', 'XRP', '--no-password',
                         '--path', xrp['derivation_path'], env={'SPECTRA_SEED': xrp['mnemonic']})
        self.endpoint('xrp', 'xrpl-json-rpc', '/xrpl')
        # Refused by the network's rules, exit 3, and nothing on disk.
        refused = self.spectra.fail('wallet', 'close', 'XRP', '--to', XRP_DESTINATION, code=3)
        assert 'trust lines' in refused['error'], refused
        assert self.spectra.run('send', 'list')['artifacts'] == [], 'a refusal builds nothing'
        self.state['blockers'] = []
        built = self.spectra.run('wallet', 'close', 'XRP', '--to', XRP_DESTINATION)['artifact']
        blob = self.sign_and_broadcast(built, '/xrpl')
        assert self.submitted == [blob], self.submitted
        assert [(row['kind'], row['amount']) for row in self.history()] == [('send', '24.8')], self.history()

    def stellar_merges_the_account_as_the_sdk_signs_it(self):
        sender, destination = merge['source'], merge['destination']
        def account(sequence):
            return {'balances': [{'balance': '5.0000000', 'asset_type': 'native'}], 'sequence': sequence,
                    'subentry_count': 0, 'num_sponsoring': 0, 'num_sponsored': 0,
                    'flags': {'auth_immutable': False}, 'data': {}}
        self.state.update(ledger=1_000, stellar_accounts={
            sender: account(str(int(merge['sequence']) - 1)), destination: account('1')})
        self.spectra.run('wallet', 'import', '--chain', 'stellar-testnet', '--name', 'XLM', '--no-password',
                         '--private-key-env', 'CLOSING_KEY',
                         env={'CLOSING_KEY': stellar_secret(bytes.fromhex(merge['seed']))})
        self.endpoint('stellar-testnet', 'horizon', '/horizon')
        built = self.spectra.run('wallet', 'close', 'XLM', '--to', destination)['artifact']
        signed = self.sign_and_broadcast(built, '/horizon')
        assert self.submitted == [signed], self.submitted
        assert [row['kind'] for row in self.history()] == ['send'], self.history()

    def near_deletes_a_function_call_key(self):
        signer, dapp = ed25519(NEAR_IMPLICIT), ed25519('33' * 32)
        self.state.update(account=NEAR_IMPLICIT, keys=[
            {'public_key': dapp, 'access_key': {'nonce': 7, 'permission': {'FunctionCall': {
                'allowance': None, 'receiver_id': 'zapp.near', 'method_names': ['play']}}}},
            {'public_key': signer, 'access_key': {'nonce': 7, 'permission': 'FullAccess'}},
        ])
        self.spectra.run('wallet', 'import', '--chain', 'near', '--name', 'NEAR', '--no-password',
                         env={'SPECTRA_SEED': ABANDON})
        self.endpoint('near', 'near-json-rpc', '/near')
        built = self.spectra.run('wallet', 'delete-key', 'NEAR', '--key', dapp)['artifact']
        signed = self.sign_and_broadcast(built, '/near')
        assert self.submitted == [signed], self.submitted
        assert [row['kind'] for row in self.history()] == ['deleteAccessKey'], self.history()

    def near_refunds_a_token_storage_deposit(self):
        signer = ed25519(NEAR_IMPLICIT)
        self.state.update(account=NEAR_IMPLICIT,
                          keys=[{'public_key': signer, 'access_key': {'nonce': 7, 'permission': 'FullAccess'}}],
                          tokens={'empty.near': {'storage_balance_of': {'total': str(NEAR_DEPOSIT), 'available': '0'},
                                                 'ft_balance_of': '0'}})
        self.spectra.run('wallet', 'import', '--chain', 'near', '--name', 'NEAR', '--no-password',
                         env={'SPECTRA_SEED': ABANDON})
        self.endpoint('near', 'near-json-rpc', '/near')
        built = self.spectra.run('wallet', 'refund-storage', 'NEAR', '--contract', 'empty.near')['artifact']
        signed = self.sign_and_broadcast(built, '/near')
        assert self.submitted == [signed], self.submitted
        assert [(row['kind'], row['amount']) for row in self.history()] == [('refundTokenStorage', '0.00125')], \
            self.history()

    def sui_merges_a_tokens_objects_with_gas_apart(self):
        self.spectra.run('wallet', 'import', '--chain', 'sui', '--name', 'SUI', '--no-password',
                         env={'SPECTRA_SEED': ABANDON})
        self.endpoint('sui', 'sui-graphql', '/sui')
        built = self.spectra.run('wallet', 'merge', 'SUI', '--coin-type', SUI_TOKEN)['artifact']
        signed = json.loads(self.sign_and_broadcast(built, '/sui'))['tx_bytes']
        assert self.submitted == [signed], self.submitted
        assert [row['kind'] for row in self.history()] == ['mergeCoins'], self.history()

    def solana_closes_its_empty_token_accounts(self):
        spl, t22 = 'TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA', 'TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb'
        owner = self.spectra.run('wallet', 'import', '--chain', 'solana', '--name', 'SOL', '--no-password',
                                 env={'SPECTRA_SEED': ABANDON})['wallet']['address']
        def account(n, program, lamports):
            return {'program': program, 'pubkey': b58encode(bytes([n] * 32)), 'account': {'lamports': lamports, 'data': {
                'parsed': {'info': {'mint': b58encode(bytes([n + 1] * 32)), 'owner': owner, 'state': 'initialized',
                                    'tokenAmount': {'amount': '0', 'decimals': 6}}}}}}
        self.state.update(owner=owner, token_accounts=[account(0x11, spl, 2039280), account(0x22, t22, 2074080)])
        self.endpoint('solana', 'solana-json-rpc', '/solana')
        built = self.spectra.run('wallet', 'close-token-accounts', 'SOL')['artifact']
        signed = self.sign_and_broadcast(built, '/solana')
        # One signature, then exactly the reviewed message.
        assert self.submitted == [signed], self.submitted
        assert base64.b64decode(signed)[65:].hex() == built['signing_payload_hex']
        assert [(row['kind'], row['amount']) for row in self.history()] == [('closeTokenAccounts', '0.00411336')], \
            self.history()


if __name__ == '__main__':
    for scenario in (WalletOperations.xrp_deletes_the_account_once_nothing_blocks_it,
                     WalletOperations.stellar_merges_the_account_as_the_sdk_signs_it,
                     WalletOperations.near_deletes_a_function_call_key,
                     WalletOperations.near_refunds_a_token_storage_deposit,
                     WalletOperations.sui_merges_a_tokens_objects_with_gas_apart,
                     WalletOperations.solana_closes_its_empty_token_accounts):
        with serve(Node, submitted=[]) as node, scratch('closing') as directory:
            scenario(WalletOperations(node, directory))
        print(scenario.__name__.replace('_', ' '), 'passed', flush=True)
