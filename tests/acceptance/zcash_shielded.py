#!/usr/bin/env python3
"""Zcash shielded funds against a loopback lightwalletd.

`spectra-zcash-fixture` (tools/zcash-fixture) serves a synthetic chain that
funds the wallet with real transactions — an Ironwood note with a memo, a
Sapling note and a transparent output — and checks each transaction it is
handed as a node would before mining it: the consensus branch and expiry,
transparent signatures over ZIP-244, Orchard-family anchors, nullifiers,
proofs and signatures, and ZIP-317's fee. It journals what each one paid
whom, decrypted with the wallet's and the recipient's viewing keys.

The wallet scans from its restore height, shields its transparent funds,
pays a shielded address with a memo and a transparent one, pays the two
payments a scanned ZIP-321 code asks for in one transaction, and a second
data directory restored from the same phrase finds the same funds and
history, as does a third watching the account by the unified full viewing
key the wallet exports. A TEX address is paid through a one-time
transparent address of the wallet's own: the second transaction is sent
again after the fixture refuses it, and the value a never-mined second
transaction leaves there is shielded back once it has expired and the
wallet's check of that address has come due.
Spending the Sapling note needs the published Sapling parameters, which only
download.z.cash serves: that is the one request beyond loopback, and it is
refused. A restore height past the server's tip scans nothing. What a
payment or a sync refuses before any network is read is tested in core."""

import base64
import sqlite3

from harness import ABANDON, ChainFixture, Spectra, prepared, scratch

# NU7, the network's upgrade since block 3,543,405.
START = 3_620_000
# The guard journals the origin it refused.
PARAMETERS = 'https://download.z.cash/'


def base64url(text):
    """A memo as ZIP-321 writes it: base64url without padding."""
    return base64.urlsafe_b64encode(text.encode()).decode().rstrip('=')


class Fixture(ChainFixture):
    """The lightwalletd fixture, its chain from START for 30 blocks."""

    def __init__(self, directory):
        super().__init__('spectra-zcash-fixture', directory, '--start', START, '--blocks', 30)
        self.url = f"http://127.0.0.1:{self.info['port']}"


class Shielded:
    """One scenario's data directory, against the fixture chain."""

    def __init__(self, chain, directory):
        self.chain = chain
        # The scenario's own guard journal: the refused parameters download is
        # expected in it, and it is otherwise empty.
        self.journal = directory / 'network.jsonl'
        self.spectra = Spectra(directory, SPECTRA_LOOPBACK_ONLY=str(self.journal),
                               SPECTRA_PASSWORD='fixture-password', SPECTRA_SEED=ABANDON)

    def check_journal(self):
        assert not self.journal.exists() or not self.journal.read_text().strip(), self.journal.read_text()

    def refuses(self, device, words, *args, code=3):
        refused = device.fail(*args, code=code)
        assert words in refused['error'], (words, refused)

    def wallet(self, device, name='Shielded', restore_height=START):
        """A Zcash wallet restored from the phrase, and the server it scans."""
        device.run('wallet', 'import', '--chain', 'zcash', '--name', name, '--restore-height', str(restore_height))
        self.serve(device)

    def serve(self, device):
        """The fixture as the only server the device's Zcash wallets read."""
        device.run('endpoints', 'custom-only', '--chain', 'zcash', 'true')
        device.run('endpoints', 'add', '--chain', 'zcash', '--api', 'lightwalletd', '--capabilities',
                   'history,broadcast,verification', self.chain.url)

    def sync(self, device, name='Shielded'):
        status = device.run('wallet', 'zcash-sync', name)['shielded']
        assert status['complete'] and status['scannedHeight'] == status['chainTipHeight'], status
        return status

    def check_comes_due(self, device, address):
        """Bring the wallet's check of one ephemeral address due, as waiting
        out its random time of about a day would."""
        changed = 0
        for database in (device.directory / 'zcash').glob('*.sqlite'):
            with sqlite3.connect(database) as wallet:
                changed += wallet.execute(
                    'UPDATE addresses SET transparent_receiver_next_check_time = 1 '
                    'WHERE cached_transparent_receiver_address = ?', (address,)).rowcount
        assert changed == 1, (address, changed)

    def history(self, device, name='Shielded'):
        rows = device.run('txs', 'page', '--wallet', name)['page']['records']
        return sorted((r['kind'], r['amount'], r['status'], r['address']) for r in rows)

    def memos(self, device, name='Shielded'):
        """Each history row's memo, by its kind and amount."""
        rows = device.run('txs', 'page', '--wallet', name)['page']['records']
        return {(r['kind'], r['amount']): r.get('memo') for r in rows}

    def send(self, device, artifact):
        """Sign a built artifact as reviewed and hand it to the fixture."""
        before = len(self.chain.accepted())
        # Proving takes a debug build seconds here, and longer on a loaded machine.
        signed = device.run('send', 'sign', artifact['id'], '--review-digest', artifact['review_digest'],
                            timeout=600)['artifact']
        assert signed['stage'] == 'Signed' and len(signed['transaction_hash']) == 64, signed
        sent = device.run('send', 'broadcast-signed', artifact['id'], '--endpoint', self.chain.url,
                          '--yes')['artifact']
        assert [a['outcome'] for a in sent['attempts']] == ['Accepted'], sent['attempts']
        mined = self.chain.accepted()
        assert len(mined) == before + 1, mined
        assert mined[-1]['txid'] == signed['transaction_hash'], (mined[-1], signed)
        return mined[-1]

    def shielded_funds_move_and_are_recovered(self):
        data = self.spectra / 'wallet'
        info = self.chain.info
        assert info['pool'] == 'ironwood', info
        self.wallet(data)

        # The scan finds the Ironwood and Sapling notes, and the transparent
        # output to shield, at the address the fixture derived.
        status = self.sync(data)
        assert (status['spendable'], status['pending'], status['shieldable']) == ('1.75', '0', '0.5'), status
        assert status['address'] == info['wallet_address'], (status, info)
        assert self.history(data) == [('receive', '0.25', 'confirmed', ''),
                                      ('receive', '1.5', 'confirmed', '')], self.history(data)
        # The memo the faucet's librustzcash builder wrote reads back with
        # its receipt; the Sapling note came with none.
        assert self.memos(data) == {('receive', '1.5'): 'fixture funding', ('receive', '0.25'): None}, \
            self.memos(data)
        wallet = data.run('wallet', 'show', 'Shielded')['wallet']
        assert wallet['address'] == info['wallet_transparent'], (wallet, info)

        # Shielding: every transparent output into the wallet's own
        # Ironwood pool, less ZIP-317's fee, paying no one.
        built = data.run('wallet', 'shield', 'Shielded')['artifact']
        assert built['operation'] == {'kind': 'shield_transparent', 'amount': '0.49985'}, built['operation']
        assert (built['review']['network_fee']['amount'], built['review']['network_fee']['bound']) == \
            ('0.00015', 'exact'), built['review']
        assert (built['recipient'], built['amount']) == (info['wallet_address'], '0.49985'), built
        mined = self.send(data, built)
        assert mined['transparent_inputs'] == [{'address': info['wallet_transparent'], 'value': 50_000_000}], mined
        assert mined['transparent_outputs'] == [] and mined['fee'] == 15_000, mined
        assert [(p['pool'], p['account'], p['value'], p['transfer']) for p in mined['paid']] == \
            [('ironwood', 'wallet', 49_985_000, 'change')], mined['paid']
        status = self.sync(data)
        assert (status['spendable'], status['shieldable']) == ('2.24985', '0'), status
        # The record of the shielding names where it went, and the scan's
        # row of it confirms that record.
        assert ('shield', '0.49985', 'confirmed', info['wallet_address']) in self.history(data), \
            self.history(data)

        # A shielded payment carries its memo to the recipient, who alone
        # reads it; the review shows it and the fee as signed.
        memo = 'thanks from spectra'
        built = data.run('wallet', 'send-shielded', 'Shielded', '--to', info['outsider_address'],
                         '--amount', '0.3', '--memo', memo)['artifact']
        assert (built['recipient'], built['amount'], built['operation']) == \
            (info['outsider_address'], '0.3', {'kind': 'shielded_payment', 'memo': memo}), built
        assert built['review']['network_fee']['amount'] == '0.0001', built['review']
        # Reviewed as any send: never paid before, and a valid address.
        assert [w['warning']['code'] for w in built['review']['warnings']] == ['new_address'], built['review']
        fields = prepared(built)
        assert (fields['uses_sapling'], fields['transparent_in_zat'], fields['fee_zat']) == \
            ('false', '0', '10000'), fields
        mined = self.send(data, built)
        # The recipient reads the payment and its memo; the sender reads it
        # back with its outgoing viewing key; the change is the wallet's.
        assert sorted((p['pool'], p['account'], p['value'], p['memo'], p['transfer']) for p in mined['paid']) == [
            ('ironwood', 'outsider', 30_000_000, memo, 'incoming'),
            ('ironwood', 'wallet', 30_000_000, memo, 'outgoing'),
            ('ironwood', 'wallet', 119_990_000, None, 'change')], mined['paid']
        assert mined['fee'] == 10_000 and mined['transparent_outputs'] == [], mined
        status = self.sync(data)
        assert status['spendable'] == '1.94975', status
        assert ('send', '0.3', 'confirmed', info['outsider_address']) in self.history(data), self.history(data)
        assert self.memos(data)[('send', '0.3')] == memo, self.memos(data)

        # Paying a transparent address spends the Sapling note first, whose
        # proof needs the Sapling parameters: offline, the download is the
        # one request refused, and nothing is signed.
        built = data.run('wallet', 'send-shielded', 'Shielded', '--to', info['outsider_transparent'],
                         '--amount', '0.1')['artifact']
        assert prepared(built)['spends_sapling'] == 'true', built
        self.refuses(data, 'Sapling parameters', 'send', 'sign', built['id'],
                     '--review-digest', built['review_digest'], code=1)
        assert {line.split('\t')[0] for line in self.journal.read_text().splitlines()} == {PARAMETERS}, \
            self.journal.read_text()
        self.journal.unlink()
        assert data.run('send', 'inspect', built['id'])['artifact']['stage'] == 'Prepared'

        # More than the Sapling note holds comes from Ironwood alone, with no
        # parameters, out to the transparent address.
        built = data.run('wallet', 'send-shielded', 'Shielded', '--to', info['outsider_transparent'],
                         '--amount', '0.5')['artifact']
        fields = prepared(built)
        assert fields['uses_sapling'] == 'false', fields
        mined = self.send(data, built)
        assert mined['transparent_outputs'] == [{'address': info['outsider_transparent'], 'value': 50_000_000}], mined
        status = self.sync(data)
        fee = int(fields['fee_zat'])
        assert status['spendable'] == f"{(194_975_000 - 50_000_000 - fee) / 1e8:.8f}".rstrip('0'), (status, fee)
        assert ('send', '0.5', 'confirmed', info['outsider_transparent']) in self.history(data), self.history(data)

        # A ZIP-321 code asking for two payments, each with its memo, reads
        # through the scanner and is paid in one transaction: two notes to the
        # outsider's Orchard receiver, at its unified address and at its own.
        memos = ('order 1', 'order 2 ✨')
        code = (f"zcash:?address={info['outsider_address']}&amount=0.2&memo={base64url(memos[0])}"
                f"&address.1={info['outsider_orchard']}&amount.1=0.05&memo.1={base64url(memos[1])}")
        scanned = data.run('send', 'scan', '--chain', 'zcash', code)
        assert (scanned['address'], scanned['amount'], scanned['memo']) == \
            (info['outsider_address'], '0.2', {'kind': 'memoText', 'value': memos[0]}), scanned
        assert scanned['further_payments'] == [
            {'address': info['outsider_orchard'], 'amount': '0.05', 'memo': memos[1]}], scanned
        further = scanned['further_payments'][0]
        built = data.run('wallet', 'send-shielded', 'Shielded', '--to', scanned['address'],
                         '--amount', scanned['amount'], '--memo', scanned['memo']['value'],
                         '--pay', f"{further['address']}={further['amount']}={further['memo']}")['artifact']
        assert (built['recipient'], built['amount'], built['operation'], built['additional_payments']) == \
            (info['outsider_address'], '0.2', {'kind': 'shielded_payment', 'memo': memos[0]},
             scanned['further_payments']), built
        fields = prepared(built)
        fee = int(fields['fee_zat'])
        assert fields['uses_sapling'] == 'false' and fee == 15_000, fields
        assert built['review']['total'] == f"{(25_000_000 + fee) / 1e8:.8f}".rstrip('0'), built['review']
        mined = self.send(data, built)
        assert sorted((p['account'], p['value'], p['memo'], p['transfer']) for p in mined['paid']
                      if p['transfer'] != 'change') == [
            ('outsider', 5_000_000, memos[1], 'incoming'), ('outsider', 20_000_000, memos[0], 'incoming'),
            ('wallet', 5_000_000, memos[1], 'outgoing'), ('wallet', 20_000_000, memos[0], 'outgoing')], mined['paid']
        assert mined['fee'] == fee and mined['transparent_outputs'] == [], mined
        self.sync(data)
        # The scan's row is the transaction: both payments, the first by its
        # place in it, and that payment's memo.
        row = [r for r in self.history(data) if r[:2] == ('send', '0.25')]
        assert len(row) == 1 and row[0][2:] in {('confirmed', info['outsider_address']),
                                                ('confirmed', info['outsider_orchard'])}, self.history(data)
        assert self.memos(data)[('send', '0.25')] in memos, self.memos(data)

        # The same phrase in a second data directory finds the same notes
        # and the same history: what it received, shielded and sent. A
        # shielded payment is recovered from the chain with its outgoing
        # viewing key, which gives the receiver it reached, not the whole
        # address it was sent to; a shielding, which only this device
        # recorded, names no address.
        recovered = self.spectra / 'restored'
        self.wallet(recovered)
        status = self.sync(recovered)
        assert status['spendable'] == data.run('wallet', 'zcash-status', 'Shielded')['shielded']['spendable']
        assert status['address'] == info['wallet_address'], status
        recovered_to = {info['outsider_address']: info['outsider_orchard'], info['wallet_address']: ''}
        expected = sorted((kind, amount, state, recovered_to.get(to, to))
                          for kind, amount, state, to in self.history(data))
        assert self.history(recovered) == expected, (self.history(recovered), expected)
        # The memos too: what it received, and what it sent, recovered with
        # its outgoing viewing key.
        assert self.memos(recovered) == self.memos(data), (self.memos(recovered), self.memos(data))

        # The account's unified full viewing key, behind the wallet's
        # password, watches it from a third data directory: the same address,
        # funds, history and memos as the phrase restored, and nothing spent.
        exported = data.run('wallet', 'export', 'Shielded', '--key', 'viewing-key', '--yes')
        key = exported['viewingKey']
        assert key.startswith('uview1') and exported['format'] == 'zcashViewingKey', exported
        watching = self.spectra / 'watched'
        self.refuses(watching, 'different network', 'wallet', 'watch', '--chain', 'zcash-testnet',
                     '--view-key', key, '--restore-height', str(START))
        self.refuses(watching, 'names its own addresses', 'wallet', 'watch', '--chain', 'zcash',
                     '--view-key', key, '--address', info['wallet_transparent'])
        watching.run('wallet', 'watch', '--chain', 'zcash', '--name', 'Watched', '--view-key', key,
                     '--restore-height', str(START))
        self.serve(watching)
        watched = watching.run('wallet', 'show', 'Watched')['wallet']
        assert watched['address'] == info['wallet_transparent'], (watched, info)
        status = self.sync(watching, 'Watched')
        restored = recovered.run('wallet', 'zcash-status', 'Shielded')['shielded']
        assert (status['spendable'], status['pending'], status['address']) == \
            (restored['spendable'], restored['pending'], restored['address']), (status, restored)
        assert self.history(watching, 'Watched') == self.history(recovered), \
            (self.history(watching, 'Watched'), self.history(recovered))
        assert self.memos(watching, 'Watched') == self.memos(recovered), \
            (self.memos(watching, 'Watched'), self.memos(recovered))
        assert watching.run('wallet', 'export', 'Watched', '--key', 'viewing-key', '--yes')['viewingKey'] == key
        self.refuses(watching, 'watch-only wallet cannot send', 'wallet', 'send-shielded', 'Watched',
                     '--to', info['outsider_address'], '--amount', '0.1')
        self.refuses(watching, 'watch-only wallet cannot send', 'wallet', 'shield', 'Watched')

    def tex(self, device, amount, refuse_after):
        """Pay the outsider's TEX address `amount` from shielded funds, the
        fixture refusing the transaction after `refuse_after` it accepts.
        Gives the artifact, the broadcast attempt and what was mined."""
        info = self.chain.info
        built = device.run('wallet', 'send-shielded', 'Shielded', '--to', info['outsider_tex'],
                           '--amount', amount)['artifact']
        signed = device.run('send', 'sign', built['id'], '--review-digest', built['review_digest'],
                            timeout=600)['artifact']
        before = len(self.chain.accepted())
        self.chain.control('refuse', refuse_after)
        sent = device.run('send', 'broadcast-signed', built['id'], '--endpoint', self.chain.url,
                          '--yes')['artifact']
        return built, signed, sent['attempts'][-1], self.chain.accepted()[before:]

    def a_tex_address_is_paid_through_a_one_time_address(self):
        data = self.spectra / 'wallet'
        info = self.chain.info
        self.wallet(data)
        before = self.sync(data)

        # A TEX address given after another recipient builds as one given
        # first: the shielded payment in the first transaction with the hop,
        # and the TEX payment from the hop.
        mixed = data.run('wallet', 'send-shielded', 'Shielded', '--to', info['outsider_address'],
                         '--amount', '0.2', '--memo', 'first',
                         '--pay', f"{info['outsider_tex']}=0.3")['artifact']
        assert (mixed['recipient'], mixed['amount'], mixed['operation'], mixed['additional_payments']) == \
            (info['outsider_address'], '0.2', {'kind': 'shielded_payment', 'memo': 'first'},
             [{'address': info['outsider_tex'], 'amount': '0.3'}]), mixed
        assert {'kind': 'tex_hop', 'amount': '0.3001'} in mixed['review']['warnings'], mixed['review']

        # More than the Sapling note holds, so Ironwood pays, unproved by
        # parameters. Reviewed as one payment of two transactions: the first leaves the
        # payment and the second's fee at a one-time transparent address of
        # the wallet's own, and the second pays the TEX address from there.
        # The second is refused, and the first's value waits.
        built, signed, attempt, mined = self.tex(data, '0.3', refuse_after=1)
        assert (built['recipient'], built['amount']) == (info['outsider_tex'], '0.3'), built
        assert {'kind': 'tex_hop', 'amount': '0.3001'} in built['review']['warnings'], built['review']
        assert attempt['outcome'] != 'Accepted' and 'pays the TEX address, was refused' in attempt['detail'], \
            attempt
        [hop] = mined
        [(hop_address, hop_value)] = [(o['address'], o['value']) for o in hop['transparent_outputs']]
        assert hop_value == 30_010_000 and hop_address not in (info['wallet_transparent'],
                                                               info['outsider_transparent']), hop
        # Sent again, the first is not: the server has it, and only the
        # second goes, spending the hop alone.
        sent = data.run('send', 'broadcast-signed', built['id'], '--endpoint', self.chain.url,
                        '--yes')['artifact']
        assert sent['attempts'][-1]['outcome'] == 'Accepted', sent['attempts']
        [payment] = self.chain.accepted()[len(self.chain.accepted()) - 1:]
        assert payment['txid'] == signed['transaction_hash'] != hop['txid'], (payment, signed)
        assert payment['transparent_inputs'] == [{'address': hop_address, 'value': 30_010_000}], payment
        assert payment['transparent_outputs'] == [{'address': info['outsider_transparent'],
                                                   'value': 30_000_000}], payment
        assert payment['fee'] == 10_000 and payment['paid'] == [], payment
        # One history row, of the payment; the hop moved nothing out.
        status = self.sync(data)
        spent = round(float(before['spendable']) - float(status['spendable']), 8)
        assert spent == round(0.3 + (hop['fee'] + payment['fee']) / 1e8, 8), (before, status, hop, payment)
        assert ('send', '0.3', 'confirmed', info['outsider_tex']) in self.history(data), self.history(data)
        assert not [row for row in self.history(data) if row[3] == hop_address], self.history(data)

        # A second payment whose second transaction is never mined: its hop
        # waits, locked to that transaction until it expires. The server is
        # asked about the hop's address only when that address's own check
        # comes due, not by every sync; seen unspent then, it is shielded
        # back alone.
        built, signed, attempt, mined = self.tex(data, '0.4', refuse_after=1)
        assert attempt['outcome'] != 'Accepted', attempt
        [hop] = mined
        hop_address = hop['transparent_outputs'][0]['address']
        status = self.sync(data)
        assert status['shieldable'] == '0', status
        # Past the 120 blocks a librustzcash transaction stays valid.
        self.chain.control('mine', 130)
        status = self.sync(data)
        assert status['shieldable'] == '0', status
        self.check_comes_due(data, hop_address)
        status = self.sync(data)
        assert status['shieldable'] == '0.4001', status
        assert ('send', '0.4', 'failed', info['outsider_tex']) in self.history(data), self.history(data)
        self.refuses(data, 'expired', 'send', 'broadcast-signed', built['id'], '--endpoint', self.chain.url,
                     '--yes', code=1)
        shield = data.run('wallet', 'shield', 'Shielded')['artifact']
        assert shield['operation'] == {'kind': 'shield_transparent', 'amount': '0.39995'}, shield['operation']
        mined = self.send(data, shield)
        assert mined['transparent_inputs'] == [{'address': hop_address, 'value': 40_010_000}], mined
        assert [(p['pool'], p['account'], p['value']) for p in mined['paid']] == \
            [('ironwood', 'wallet', 39_995_000)], mined['paid']
        recovered = self.sync(data)
        assert recovered['shieldable'] == '0', recovered
        assert round(float(recovered['spendable']) - float(status['spendable']), 8) == 0.39995, \
            (recovered, status)

    def a_restore_height_past_the_servers_tip_scans_nothing(self):
        self.wallet(self.spectra, restore_height=START + 10_000)
        self.refuses(self.spectra, 'past the chain', 'wallet', 'zcash-sync', 'Shielded')


if __name__ == '__main__':
    with scratch('zcash') as directory, Fixture(directory) as chain:
        # Each scenario reads the chain the ones before it left.
        for scenario in (Shielded.shielded_funds_move_and_are_recovered,
                         Shielded.a_tex_address_is_paid_through_a_one_time_address,
                         Shielded.a_restore_height_past_the_servers_tip_scans_nothing):
            with scratch('zcash-data') as data:
                case = Shielded(chain, data)
                scenario(case)
                case.check_journal()
            print(scenario.__name__.replace('_', ' '), 'passed', flush=True)
