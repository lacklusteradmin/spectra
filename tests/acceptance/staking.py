#!/usr/bin/env python3
"""Account-chain staking through durable CLI stages; loopback only.

One stake per network, each command a fresh process over the same data
directory: built and reopened exactly, refused at broadcast without a
submission, lost in flight, retried with the same bytes, and recovered from
the exact signed hash. Polkadot's pool stake recovers from a finalized block.
What a position, a build or a signature refuses is tested in core.
"""
import base64
import hashlib
import json
import urllib.parse

from harness import (ABANDON, ARGS, POLKADOT_ASSET_HUB_VERSION, SUI_GENESIS, JsonRpc, RpcError, Spectra,
                     asks_for_metadata, b58decode, b58encode, checked, fixture, metadata_v15, scale_compact, scratch,
                     serve, sui_object, sui_objects, sui_simulated)

def aptos_call(raw):
    """The entry function, arguments, max gas and Ed25519 signature of an
    Aptos SignedTransaction's BCS: an entry-function call without type
    arguments, as delegation calls are."""
    at = 0

    def take(n):
        nonlocal at
        at += n
        return raw[at - n:at]

    def uleb():
        value = shift = 0
        while True:
            byte = take(1)[0]
            value |= (byte & 0x7f) << shift
            shift += 7
            if byte < 0x80:
                return value

    def vector():
        return take(uleb())

    take(32 + 8)
    assert take(1) == b'\x02', 'an entry function'
    take(32)
    function = vector().decode() + '::' + vector().decode()
    assert uleb() == 0, 'no type arguments'
    arguments = [vector() for _ in range(uleb())]
    max_gas = int.from_bytes(take(8), 'little')
    take(8 + 8 + 1)
    assert take(1) == b'\x00', 'an Ed25519 authenticator'
    vector()
    return function, arguments, max_gas, vector()




class Node(JsonRpc):
    """A node of whichever chain `state['chain']` names: Aptos's REST API,
    Sui's GraphQL, or another's JSON-RPC. What it refuses is recorded in
    `state['errors']`."""

    def do_GET(self):
        state = self.state
        path = urllib.parse.urlsplit(self.path).path
        assert state['chain'] == 'aptos', path
        if path == '/':
            return self.reply({'chain_id': 1, 'ledger_version': '100', 'ledger_timestamp': '1800000000000000'})
        if path == '/estimate_gas_price':
            return self.reply({'gas_estimate': state['gas_price']})
        if '/resource/' in path:
            return self.reply({'data': {'locked_until_secs': '1900000000'}})
        if path.startswith('/accounts/'):
            return self.reply({'sequence_number': str(state['nonce'])})
        if path.startswith('/transactions/by_hash/'):
            return self.reply({'hash': path.rsplit('/', 1)[1], 'type': 'pending_transaction'} if not state['final'] else
                              {'hash': state['hash'], 'type': 'user_transaction', 'version': '101', 'success': state['succeeded']})
        state['errors'].append(path)
        self.reply({'message': 'unexpected GET'}, 404)

    def do_POST(self):
        if self.state['chain'] == 'sui':
            request = self.body()
            try:
                return self.reply({'data': self.sui(request['operationName'], request['variables'])})
            except (AssertionError, KeyError, ValueError) as error:
                self.state['errors'].append((request.get('operationName'), str(error)))
                return self.reply({'data': None, 'errors': [{'message': 'fixture rejected the request'}]})
        if self.state['chain'] != 'aptos':
            return super().do_POST()
        path = urllib.parse.urlsplit(self.path).path
        try:
            raw = self.raw_body()
            signed = self.headers['Content-Type'] == 'application/x.aptos.signed_transaction+bcs'
            self.aptos(raw if signed else json.loads(raw), path)
        except (AssertionError, KeyError, ValueError) as error:
            self.state['errors'].append((path, str(error)))
            self.reply({'message': 'fixture rejected ' + path}, 400)

    def call(self, method, params):
        try:
            return getattr(self, self.state['chain'])(method, params)
        except (AssertionError, KeyError, ValueError) as error:
            self.state['errors'].append((method, str(error)))
            raise RpcError(-32601, 'fixture rejected ' + method)

    def solana(self, method, params):
        s = self.state
        if method == 'getGenesisHash':
            return '5eykt4UsFv8P8NJdTREpY1vzqKqZKvdpKuc147dw2N9d'
        if method == 'getLatestBlockhash':
            return {'value': {'blockhash': b58encode(bytes([0x33]) * 32), 'lastValidBlockHeight': 1000}}
        if method == 'isBlockhashValid':
            return {'value': s['block_valid']}
        if method == 'getVoteAccounts':
            return {'current': [{'votePubkey': s['target'], 'commission': 5, 'activatedStake': 2000000000}], 'delinquent': []}
        if method == 'getStakeMinimumDelegation':
            return {'value': 1000000000}
        if method == 'getMinimumBalanceForRentExemption':
            # A stake account's 200 bytes, and the payer's none.
            return {200: 2282880, 0: 890880}[params[0]]
        if method == 'getBalance':
            return {'value': s['balance']}
        if method == 'getFeeForMessage':
            return {'value': 5000}
        if method == 'simulateTransaction':
            assert params[1]['sigVerify'] is False
            raw = base64.b64decode(params[0])
            assert raw[0] == 1 and raw[1:65] == bytes(64)
            return {'value': {'err': None if s['simulation'] else {'InstructionError': [0, 'Custom']}}}
        if method == 'sendTransaction':
            raw = base64.b64decode(params[0])
            assert b58encode(raw[1:65]) == s['hash']
            s['submitted'].append(params[0])
            return b58encode(bytes([0x55]) * 64) if s['foreign'] else s['hash']
        if method == 'getSignatureStatuses':
            return {'value': [None if not s['final'] else {'confirmationStatus': 'finalized', 'slot': 101, 'err': None if s['succeeded'] else {'InstructionError': [0, 'Custom']}}]}
        raise AssertionError(method)

    def sui(self, operation, variables):
        """Sui GraphQL: the staking system, one validator and the owner's one
        SUI coin."""
        s = self.state
        coin = sui_object(s['owner'], '0x' + '33' * 32, 7, '0x2::coin::Coin<0x2::sui::SUI>', {'balance': str(s['balance'])})
        if operation == 'Chain':
            return {'chainIdentifier': SUI_GENESIS, 'checkpoint': {'sequenceNumber': 100}}
        if operation == 'Epoch':
            return {'epoch': {'epochId': 10, 'referenceGasPrice': '1000'}}
        if operation == 'Validators':
            return {'epoch': {'validatorSet': {'activeValidators': {'pageInfo': {'hasNextPage': False, 'endCursor': None},
                    'nodes': [{'contents': {'json': {
                        'metadata': {'sui_address': s['target'], 'name': 'Fixture validator', 'description': '', 'project_url': ''},
                        'commission_rate': '500', 'staking_pool': {'id': '0x' + '99' * 32, 'sui_balance': '2000000000'}}}}]}}}}
        if operation == 'Objects':
            assert variables['owner'] == s['owner'] and variables['type'] == '0x2::coin::Coin<0x2::sui::SUI>', variables
            return sui_objects(coin)
        if operation == 'Object':
            if variables['id'] == '0x5':
                return {'object': {'address': '0x5', 'version': 9, 'digest': '1' * 32,
                        'owner': {'__typename': 'Shared', 'initialSharedVersion': 1},
                        'asMoveObject': {'contents': {'type': {'repr': '0x3::sui_system::SuiSystemState'}, 'json': {}}}}}
            assert variables['id'] == coin['address'], variables
            return {'object': {**coin, 'asMoveObject': {'contents': coin['contents']}}}
        if operation == 'Simulate':
            assert base64.b64decode(variables['transaction']['bcs']['value']).startswith(b'\0\0')
            return sui_simulated(s['simulation'])
        if operation == 'Execute':
            raw = base64.b64decode(variables['transaction'])
            assert b58encode(hashlib.blake2b(b'TransactionData::' + raw, digest_size=32).digest()) == s['hash']
            s['submitted'].append(variables)
            digest = b58encode(bytes([0x55]) * 32) if s['foreign'] else s['hash']
            return {'executeTransaction': {'effects': {'digest': digest, 'status': 'SUCCESS', 'executionError': None}}}
        if operation == 'Status':
            assert variables['digest'] == s['hash'], variables
            return {'transactionEffects': {'digest': s['hash'], 'checkpoint': {'sequenceNumber': 101},
                    'status': 'SUCCESS' if s['succeeded'] else 'FAILURE'} if s['final'] else None}
        raise AssertionError(operation)

    def aptos(self, body, path):
        s = self.state
        if path == '/view':
            function = body['function'].rsplit('::', 1)[1]
            result = {'delegation_pool_exists': [True], 'get_stake': ['2000000000', '1000000000', '0'],
                      'get_pending_withdrawal': [False, '1000000000'], 'operator_commission_percentage': ['500'],
                      'delegator_allowlisted': [True], 'get_add_stake_fee': ['1000000'],
                      'balance': [str(s['balance'])]}[function]
            return self.reply(result)
        if path == '/transactions/simulate':
            function, arguments, max_gas, signature = aptos_call(body)
            assert signature == bytes(64)
            assert function == 'delegation_pool::add_stake'
            result = {'success': s['simulation'], 'vm_status': 'Executed' if s['simulation'] else 'ABORT', 'gas_used': '10000',
                      'max_gas_amount': '200000' if 'estimate_max' in self.path else str(max_gas),
                      'events': [{'type': '0x1::delegation_pool::AddStake',
                                  'data': {'amount_added': str(int.from_bytes(arguments[1], 'little'))}}]}
            return self.reply([result])
        if path == '/transactions':
            s['submitted'].append(body)
            return self.reply({'hash': '0x' + '55'*32 if s['foreign'] else s['hash']})
        raise AssertionError(path)

    def near(self, method, params):
        s = self.state
        if method == 'status':
            return {'chain_id': 'mainnet'}
        if method == 'block':
            if params.get('finality') == 'optimistic':
                return {'header': {'hash': b58encode(bytes([0x66])*32), 'height': 96501 if s.get('expired') else 10001}}
            return {'header': {'hash': b58encode(bytes([0x33])*32), 'height': 10000}}
        if method == 'gas_price':
            return {'gas_price': str(s['gas_price'])}
        if method == 'EXPERIMENTAL_protocol_config':
            config=fixture('near-staking-fee-protocol86.json')
            config['transaction_validity_period']=86400
            config['runtime_config']['storage_amount_per_byte']='10000000000000000000'
            return config
        if method == 'query':
            request = params['request_type']
            if request == 'view_access_key':
                return {'nonce': s['nonce'], 'permission': 'FullAccess' if s['authority'] else {'FunctionCall': {}}}
            if request == 'view_account':
                return {'amount': str(s['balance']), 'storage_usage': 1000, 'locked': '0'}
            assert request == 'call_function'
            name = params['method_name']
            if name == 'get_account':
                owner = json.loads(base64.b64decode(params['args_base64']))['account_id']
                value = {'account_id': owner, 'staked_balance': str(2*10**24), 'unstaked_balance': str(10**24), 'can_withdraw': False}
            else:
                value = {'is_whitelisted': True, 'get_owner_id': 'operator.near', 'is_staking_paused': False,
                         'get_reward_fee_fraction': {'numerator': 5, 'denominator': 100}}[name]
            return {'result': list(json.dumps(value).encode()), 'block_height': 100, 'logs': []}
        if method == 'broadcast_tx_commit':
            raw = base64.b64decode(params[0])
            assert b58encode(hashlib.sha256(raw[:-65]).digest()) == s['hash']
            s['submitted'].append(params[0])
            return {'transaction': {'hash': b58encode(bytes([0x55])*32) if s['foreign'] else s['hash']}}
        if method == 'tx':
            return {'transaction': {'hash': s['hash'], 'signer_id': s['owner']},
                    'final_execution_status': 'FINAL' if s['final'] else 'INCLUDED',
                    'status': {'SuccessValue': ''} if s['succeeded'] else {'Failure': {'ActionError': {}}}}
        raise AssertionError(method)

    def polkadot(self,method,params):
        s=self.state
        vectors=s['vectors']
        block=lambda number:'0x'+number.to_bytes(32,'big').hex()
        if method=='chain_getBlockHash':
            return '0x68d56f15f85d3136970ec16946040bc1752654e906147f7e43e9d539d7c3de2f' if params==[0] else block(params[0] if params else s['finalized'])
        if method=='chain_getFinalizedHead':
            return block(s['finalized'])
        if method=='chain_getHeader':
            return {'number':hex(int(params[0],16))}
        if method=='state_getRuntimeVersion':
            return POLKADOT_ASSET_HUB_VERSION
        if asks_for_metadata(method,params):
            return metadata_v15('asset-hub-polkadot-metadata.scale')
        if method=='state_getKeysPaged':
            return [vectors['state']['pool']['key']] if len(params)<3 or params[2] is None else []
        if method=='state_getStorage':
            key=params[0]
            if key=='0x26aa394eea5630e07c48ae0c9558cef780d41e5e16056765bc8461851072c9d7':
                # One System::ExtrinsicSuccess event with empty topics.
                return '0x'+(scale_compact(1)+bytes(5)+bytes(2)+bytes(4)+bytes(1)).hex()
            if key.startswith('0x26aa394eea5630e07c48ae0c9558cef7b99d'):
                return '0x'+(s['nonce'].to_bytes(4,'little')+bytes(12)+s['balance'].to_bytes(16,'little')+bytes(48)).hex()
            member_key=vectors['state']['member']['key']
            # Metadata declares Twox64Concat. The independent SDK fixture proves
            # that layout; this fresh owner must occupy this exact storage map.
            if len(key)==len(member_key) and key.startswith(member_key[:66]) and key.endswith(s['public'].hex()):
                return vectors['state']['member']['hex']
            for name,row in vectors['state'].items():
                if key==row['key']:
                    return row['hex']
            raise AssertionError(key)
        if method=='state_call':
            call=params[0]
            raw=bytes.fromhex(params[1][2:])
            if call=='NominationPoolsApi_points_to_balance':
                amount=int.from_bytes(raw[4:],'little')*9//10
                return '0x'+amount.to_bytes(16,'little').hex()
            if call=='NominationPoolsApi_balance_to_points':
                amount=int.from_bytes(raw[4:],'little')*10//9
                return '0x'+amount.to_bytes(16,'little').hex()
            if call=='NominationPoolsApi_pending_rewards':
                return '0x'+(30000000000).to_bytes(16,'little').hex()
            if call in ('NominationPoolsApi_member_needs_delegate_migration','NominationPoolsApi_pool_needs_delegate_migration'):
                return '0x00'
            if call=='NominationPoolsApi_member_pending_slash':
                return '0x'+'00'*16
            raise AssertionError(call)
        if method=='system_accountNextIndex':
            return s['nonce']
        if method=='payment_queryInfo':
            return {'partialFee':str(s['fee'])}
        if method=='author_submitExtrinsic':
            assert '0x'+hashlib.blake2b(bytes.fromhex(params[0][2:]),digest_size=32).hexdigest()==s['hash']
            s['submitted'].append(params[0])
            return '0x'+'55'*32 if s['foreign'] else s['hash']
        if method=='chain_getBlock':
            return {'block':{'header':{'number':hex(int(params[0],16)), 'parentHash':block(int(params[0],16)-1)},'extrinsics':s['submitted'][:1] if int(params[0],16)==101 else []}}
        raise AssertionError(method)



def account_case(chain):
    """A stake lost in flight, retried with the same bytes from a new
    process, then recovered from its exact hash once final."""
    target = b58encode(bytes([0x22])*32) if chain=='solana' else ('validator.poolv1.near' if chain=='near' else '0x'+'22'*32)
    with serve(Node, chain=chain, owner='', nonce=7, balance=100*10**{'solana':9, 'sui':9, 'aptos':8, 'near':24}[chain],
               gas_price=100 if chain=='aptos' else 100000000, authority=True, simulation=True, block_valid=True,
               foreign=True, final=False, succeeded=True, submitted=[], errors=[], hash=None, target=target) as node, \
            scratch('staking') as directory:
        s, endpoint = node.state, node.url
        run = checked(Spectra(directory, SPECTRA_SEED=ABANDON), s['errors'])
        api = {'solana':'solana-json-rpc', 'sui':'sui-graphql', 'aptos':'aptos-rest', 'near':'near-json-rpc'}[chain]
        s['owner'] = run('wallet','import','--chain',chain,'--name','Stake','--no-password')['wallet']['address']
        run('endpoints','add','--chain',chain,'--api',api,'--capabilities','staking,balance,fee,verification,broadcast',endpoint)
        amount = '20' if chain=='aptos' else '2'
        prepared = run('staking','build','Stake','--chain',chain,'--action','stake','--validator',s['target'],'--amount',amount)['artifact']
        assert prepared['staking']['action']=='stake' and prepared['review']['staking'] and prepared['review']['network_fee']['amount'], prepared
        assert run('send','inspect',prepared['id'])['artifact']==prepared
        signed = run('send','sign',prepared['id'],'--review-digest',prepared['review_digest'],'--endpoint',endpoint)['artifact']
        s['hash'] = signed['transaction_hash']
        assert s['hash'] and signed['signed_payload'] and not s['submitted'], signed
        broadcast = ('send','broadcast-signed',signed['id'],'--endpoint',endpoint,'--yes')
        # Broadcast reads the network again: a refusal submits nothing.
        refusal = 'authority' if chain=='near' else 'simulation'
        s[refusal]=False; run(*broadcast, success=False); s[refusal]=True
        assert not s['submitted']
        # The node's answer names another hash: submitted, outcome unknown.
        first = run(*broadcast)['artifact']
        assert first['attempts'][-1]['outcome']=='Uncertain' and first['transaction_hash']==s['hash'], first
        assert run('send','inspect',signed['id'])['artifact']==first
        s['foreign']=False
        accepted = run(*broadcast)['artifact']
        assert accepted['attempts'][-1]['outcome']=='Accepted', accepted
        assert len(s['submitted'])==2 and s['submitted'][0]==s['submitted'][1], s['submitted']
        # Final now, with a newer nonce and an expired blockhash or block:
        # the exact signed hash decides, and nothing is sent again.
        s['final']=True; s['nonce']+=1; s['block_valid']=False; s['expired']=chain=='near'
        run('staking','recheck','--id',signed['id'])
        refused = run(*broadcast, success=False)
        assert 'already confirmed' in refused['error'], refused
        assert len(s['submitted'])==2, s['submitted']
        record = run('txs','show',signed['id'])['record']
        assert record['transactionHash']==s['hash'] and record['status']=='confirmed', record
        print(f'{chain}: reviewed stake, refused broadcast, uncertain retry and exact finality recovery passed', flush=True)


def polkadot_case():
    with serve(Node, chain='polkadot', owner='', public=bytes(), nonce=7, balance=1000000000000000, fee=1000000,
               finalized=100, foreign=True, submitted=[], errors=[], hash=None,
               vectors=fixture('polkadot-staking-vectors.json')) as node, scratch('staking-dot') as directory:
        s, endpoint = node.state, node.url
        run = checked(Spectra(directory, SPECTRA_SEED=ABANDON), s['errors'])
        s['owner']=run('wallet','import','--chain','polkadot','--name','Stake','--no-password')['wallet']['address']
        s['public']=b58decode(s['owner'])[1:33]
        run('endpoints','add','--chain','polkadot','--api','substrate-json-rpc','--capabilities','staking,balance,fee,verification,broadcast',endpoint)
        prepared=run('staking','build','Stake','--action','stake','--validator','7','--amount','1')['artifact']
        signed=run('send','sign',prepared['id'],'--review-digest',prepared['review_digest'],'--endpoint',endpoint)['artifact']
        s['hash']=signed['transaction_hash']
        assert run('send','inspect',signed['id'])['artifact']==signed
        broadcast=('send','broadcast-signed',signed['id'],'--endpoint',endpoint,'--yes')
        uncertain=run(*broadcast)['artifact']
        assert uncertain['attempts'][-1]['outcome']=='Uncertain',uncertain
        s['finalized']=101
        refusal=run(*broadcast,success=False)
        assert 'already confirmed' in refusal['error'],refusal
        assert len(s['submitted'])==1,s['submitted']
        run('staking','recheck','--id',signed['id'])
        refusal=run(*broadcast,success=False)
        assert 'already final; do not rebroadcast' in refusal['error'],refusal
        record=run('txs','show',signed['id'])['record']
        assert record['transactionHash']==s['hash'] and record['status']=='confirmed',record
        print('polkadot: nomination-pool stake, durable uncertain submission and finalized event recovery passed',flush=True)


if __name__=='__main__':
    # After the binary, the networks to run; every one when none is named.
    selected = ARGS
    for chain in ('solana','sui','aptos','near'):
        if not selected or chain in selected:
            account_case(chain)
    if not selected or 'polkadot' in selected:
        polkadot_case()
