#!/usr/bin/env python3
"""Official Monero proofs for core/tests/fixtures/monero-proofs.json.

Made by the official wallet that ships with monerod (v0.18.5.5, the
mac-armv8 archive whose SHA-256 is
4a485d50ffe30bcf1db92e841c554b00ef2a1eec5b134eacec5281aff00bf16c), on an
offline regtest chain: monero-wallet-rpc makes and checks every proof and
monero-wallet-cli writes the key image file. Spectra takes no part.

Wallet A mines, then pays wallet B twice: a subaddress and the primary
address in one transaction, which carries additional keys, and a subaddress
alone, whose transaction key is r·D. The fixture holds each transaction, A's
transaction keys, the payment proofs both make (`OutProofV2` by A,
`InProofV2` by B) with what the official check found, A's spend proof of the
first transaction with each input's ring, B's reserve proofs of all it holds
and of 0.3 XMR in account 0 (checked after B spends one of their outputs,
so part shows spent), and B's key image file with the key images and output
keys wallet-rpc lists for the same outputs. All of it is public test
material with no value: B's keys are in the fixture.

Usage: generate-monero-proof-vectors.py --monerod /path/to/verified/monerod
"""
import argparse, json, pathlib, subprocess, sys, tempfile, urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tests/acceptance'))
from monero_regtest import official_wallet, regtest, rpc  # noqa: E402

FIXTURE = ROOT / 'core/tests/fixtures/monero-proofs.json'
PICONEROS = 10 ** 12
MESSAGE = 'Spectra fixture'


def transactions(daemon, hashes):
    """Each transaction's full hex, and whether the daemon has it mined."""
    answer = json.load(urllib.request.urlopen(daemon + '/get_transactions', json.dumps(
        {'txs_hashes': hashes, 'decode_as_json': False, 'prune': False}).encode(), timeout=60))
    assert answer['status'] == 'OK' and not answer.get('missed_tx'), answer
    return {row['tx_hash']: row['as_hex'] for row in answer['txs'] if not row['in_pool']}


def ring_keys(daemon, transaction):
    """Each input's ring, as its members' keys, with the key image."""
    decoded = json.loads(json.load(urllib.request.urlopen(daemon + '/get_transactions', json.dumps(
        {'txs_hashes': [transaction], 'decode_as_json': True}).encode(), timeout=60))['txs'][0]['as_json'])
    rings = []
    for vin in decoded['vin']:
        key = vin['key']
        indexes, total = [], 0
        for offset in key['key_offsets']:
            total += offset
            indexes.append(total)
        outs = json.load(urllib.request.urlopen(daemon + '/get_outs', json.dumps(
            {'outputs': [{'amount': 0, 'index': i} for i in indexes]}).encode(), timeout=60))['outs']
        rings.append({'key_image': key['k_image'], 'ring': [out['key'] for out in outs]})
    return rings


def mine(daemon, address, blocks):
    rpc(daemon, 'generateblocks', {'wallet_address': address, 'amount_of_blocks': blocks})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--monerod', required=True, help='the official daemon, verified')
    monerod = str(pathlib.Path(parser.parse_args().monerod).resolve())
    cli = pathlib.Path(monerod).with_name('monero-wallet-cli')
    with tempfile.TemporaryDirectory(prefix='spectra-monero-proofs-') as scratch:
        directory = pathlib.Path(scratch)
        with regtest(monerod, directory) as daemon:
            fixture = {'message': MESSAGE}
            with official_wallet(monerod, directory, daemon) as wallet:
                wallet('create_wallet', filename='b', password='', language='English')
                b = wallet('get_address')['address']
                b_sub = wallet('create_address', account_index=0)['address']
                b_keys = {kind: wallet('query_key', key_type=kind)['key'] for kind in ('view_key', 'spend_key')}
                wallet('close_wallet')

                wallet('create_wallet', filename='a', password='', language='English')
                a = wallet('get_address')['address']
                mine(daemon, a, 100)
                wallet('refresh')
                both = wallet('transfer', destinations=[{'amount': PICONEROS, 'address': b_sub},
                                                        {'amount': PICONEROS // 2, 'address': b}])['tx_hash']
                alone = wallet('transfer', destinations=[{'amount': PICONEROS * 3 // 10, 'address': b_sub}])['tx_hash']
                mine(daemon, a, 11)
                wallet('refresh')
                payments = []
                for txid, address in ((both, b_sub), (both, b), (alone, b_sub)):
                    proof = wallet('get_tx_proof', txid=txid, address=address, message=MESSAGE)['signature']
                    checked = wallet('check_tx_proof', txid=txid, address=address, message=MESSAGE, signature=proof)
                    assert checked['good'] and proof.startswith('OutProofV2'), checked
                    payments.append({'txid': txid, 'address': address, 'signature': proof,
                                     'received': checked['received']})
                tx_keys = {txid: wallet('get_tx_key', txid=txid)['tx_key'] for txid in (both, alone)}
                spend = wallet('get_spend_proof', txid=both, message=MESSAGE)['signature']
                assert wallet('check_spend_proof', txid=both, message=MESSAGE, signature=spend)['good']
                wallet('close_wallet')

                wallet('open_wallet', filename='b', password='')
                wallet('refresh')
                for txid, address in ((both, b_sub), (both, b), (alone, b_sub)):
                    proof = wallet('get_tx_proof', txid=txid, address=address, message=MESSAGE)['signature']
                    checked = wallet('check_tx_proof', txid=txid, address=address, message=MESSAGE, signature=proof)
                    assert checked['good'] and proof.startswith('InProofV2'), checked
                    payments.append({'txid': txid, 'address': address, 'signature': proof,
                                     'received': checked['received']})
                reserves = [
                    {'signature': wallet('get_reserve_proof', all=True, message=MESSAGE)['signature']},
                    {'signature': wallet('get_reserve_proof', all=False, account_index=0,
                                         amount=PICONEROS * 3 // 10, message=MESSAGE)['signature']},
                ]
                # B spends one of the outputs its reserve proofs hold.
                b_spend = wallet('transfer', destinations=[{'amount': PICONEROS // 5, 'address': a}])['tx_hash']
                mine(daemon, a, 1)
                wallet('refresh')
                for reserve in reserves:
                    checked = wallet('check_reserve_proof', address=b, message=MESSAGE,
                                     signature=reserve['signature'])
                    assert checked['good'], checked
                    reserve.update(total=checked['total'], spent=checked['spent'])
                assert reserves[0]['spent'] > 0, reserves
                # What the key image file below holds, as wallet-rpc lists it.
                outputs = wallet('incoming_transfers', transfer_type='all')['transfers']
                images = wallet('export_key_images', all=True)
                wallet('store')
                wallet('close_wallet')

            key_images = directory / 'key-images'
            subprocess.run([str(cli), '--wallet-file', str(directory / 'official' / 'b'), '--password', '',
                            '--offline', '--shared-ringdb-dir', str(directory / 'ringdb'),
                            '--log-file', str(directory / 'cli.log'), 'export_key_images', 'all', str(key_images)],
                           stdin=subprocess.DEVNULL, capture_output=True, check=True, timeout=120)

            fixture.update(
                a=a,
                b={'address': b, 'subaddress': b_sub, 'private_view_key': b_keys['view_key'],
                   'private_spend_key': b_keys['spend_key']},
                transactions=transactions(daemon, [both, alone]),
                tx_keys=tx_keys,
                payments=payments,
                spend={'txid': both, 'signature': spend, 'rings': ring_keys(daemon, both)},
                reserves=reserves,
                key_image_spent={image: status != 0 for image, status in zip(
                    [o['key_image'] for o in outputs],
                    json.load(urllib.request.urlopen(daemon + '/is_key_image_spent', json.dumps(
                        {'key_images': [o['key_image'] for o in outputs]}).encode(), timeout=60))['spent_status'])},
                key_images={
                    'file': key_images.read_bytes().hex(),
                    'offset': images['offset'],
                    'signed': images['signed_key_images'],
                    'output_keys': [o['pubkey'] for o in outputs],
                },
            )
    FIXTURE.write_text(json.dumps(fixture, indent=1) + '\n')
    print(f'wrote {FIXTURE.relative_to(ROOT)}')


if __name__ == '__main__':
    main()
