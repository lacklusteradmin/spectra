#!/usr/bin/env python3
"""Zcash mainnet transactions mined under NU7 (consensus branch 0x77190ad9),
as Zebra decodes them for the built-in Blockbook: a transparent V5 payment
and a V6 transaction shielding a transparent output into Ironwood, each with
the outputs it spends, which ZIP 244 signs over.

python3 -B tests/vectors/generate-zcash-nu7-vectors.py
"""
import json
import pathlib
import urllib.request

BLOCKBOOK = 'https://blockbook.zec.zelcore.io'
TRANSACTIONS = {
    'transparent': '7d64ddef6c1f4f722b7d61953db9a6695864dd2a3a244b5affd1789683633210',
    'shielding': '0868e15ff767fa6ca34cc21acd2c1edf5916ba027d0627aeb64cc7b6ecd457bb',
}


def get(path):
    request = urllib.request.Request(BLOCKBOOK + path, headers={'User-Agent': 'spectra-test-vectors'})
    with urllib.request.urlopen(request, timeout=30) as reply:
        return json.load(reply)


def vector(txid):
    tx = get(f'/api/v2/tx-specific/{txid}')
    assert tx['txid'] == txid and tx['in_active_chain']
    spent = []
    for input in tx['vin']:
        funding = get(f'/api/v2/tx-specific/{input["txid"]}')
        output = funding['vout'][input['vout']]
        assert output['n'] == input['vout']
        spent.append({'value': output['valueZat'], 'script_pubkey': output['scriptPubKey']['hex']})
    return {
        'txid': txid,
        'height': tx['height'],
        'block': tx['blockhash'],
        'version': tx['version'],
        'expiry_height': tx['expiryheight'],
        'hex': tx['hex'],
        'spent': spent,
    }


status = get('/api/v2')['backend']
path = pathlib.Path(__file__).resolve().parents[2] / 'core/tests/fixtures/zcash-nu7-transactions.json'
path.write_text(json.dumps({
    'provenance': f'{BLOCKBOOK} ({status["subversion"]}), Zcash mainnet; NU7 active from block 3,543,405',
    **{name: vector(txid) for name, txid in TRANSACTIONS.items()},
}, indent=2) + '\n')
