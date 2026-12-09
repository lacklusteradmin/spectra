"""The sending half of BIP-352's test vectors, for
core/tests/fixtures/silent-payment-sends.json.

python3 -B tests/vectors/extract-bip352-send-vectors.py \
    PATH/TO/send_and_receive_test_vectors.json

The source is the BIP's own send_and_receive_test_vectors.json (bitcoin/bips,
bip-0352/), as libsecp256k1 ships it in its silentpayments module
(secp256k1-sys 0.14.1, depend/secp256k1/src/modules/silentpayments/
bip352_send_and_receive_test_vectors.json, sha256 f5f9ed4a…). Each case keeps
what a sender is given and must produce: every input's outpoint, the script
it spends and its key, the eligible inputs' public keys, the recipients
(with BIP-352's repeat count) and the acceptable output sets, an empty set
where sending must fail.
"""
import hashlib
import json
import sys

path = sys.argv[1]
raw = open(path, 'rb').read()
cases = []
for test in json.loads(raw):
    for sending in test['sending']:
        given, expected = sending['given'], sending['expected']
        cases.append({
            'comment': test['comment'],
            'inputs': [{
                'txid': vin['txid'],
                'vout': vin['vout'],
                'script': vin['prevout']['scriptPubKey']['hex'],
                'privateKey': vin['private_key'],
            } for vin in given['vin']],
            'eligibleKeys': expected['input_pub_keys'],
            'recipients': [{
                'address': recipient['address'],
                'scanKey': recipient['scan_pub_key'],
                'spendKey': recipient['spend_pub_key'],
                'count': recipient.get('count', 1),
            } for recipient in given['recipients']],
            'outputs': expected['outputs'],
        })
with open('core/tests/fixtures/silent-payment-sends.json', 'w') as out:
    json.dump({
        'provenance': 'BIP-352 send_and_receive_test_vectors.json (tests/vectors/extract-bip352-send-vectors.py)',
        'sourceSha256': hashlib.sha256(raw).hexdigest(),
        'cases': cases,
    }, out, indent=2)
    out.write('\n')
