// The providers Bitcoin dapps call, injected by a front end's browser at
// document start into a Bitcoin wallet's pages; it defines nothing in a
// frame inside the page:
//
// - Sats Connect's `BitcoinProvider.request(method, params)`, as
//   `window.SpectraProviders.BitcoinProvider`, `window.BitcoinProvider`
//   where no other wallet set it, and an entry in `window.btc_providers`.
//   It resolves with a JSON-RPC response, an error included, as Xverse's
//   does.
// - Babylon's `window.btcwallet`, where no other wallet set it, whose
//   promises reject with an error.
//
// Each turns its call into core's, `{id, method, params}`, posted as JSON
// to the front end, which hands it to core and posts core's answer back:
// `{id, result}` or `{id, error: {code, info}}`. On Apple platforms the
// `spectraDapp` message handler answers each post's promise; on Android the
// `spectraDapp` web message listener answers by posting back the answer,
// matched here by its id.
(() => {
  if (window.top !== window) return;
  const ios = window.webkit && window.webkit.messageHandlers
    && window.webkit.messageHandlers.spectraDapp;
  const android = window.spectraDapp;
  if ((!ios && !android) || window.SpectraProviders) return;
  const NETWORK = '__SPECTRA_NETWORK__';
  const ICON = '__SPECTRA_ICON__';
  const pending = new Map();
  let next = 0;
  const settle = (answer, resolve, reject) => {
    if ('error' in answer) reject(answer.error);
    else resolve(answer.result);
  };
  if (!ios) {
    android.onmessage = (event) => {
      const answer = JSON.parse(event.data);
      const waiting = pending.get(answer.id);
      if (!waiting) return;
      pending.delete(answer.id);
      settle(answer, waiting.resolve, waiting.reject);
    };
  }
  const call = (method, params) => new Promise((resolve, reject) => {
    next += 1;
    const message = JSON.stringify({ id: next, method, params });
    if (ios) {
      ios.postMessage(message).then(
        (answer) => settle(JSON.parse(answer), resolve, reject),
        () => reject({ code: -32603, info: 'The wallet did not answer' }),
      );
    } else {
      pending.set(next, { resolve, reject });
      android.postMessage(message);
    }
  });
  const invalid = (info) => Promise.reject({ code: -32602, info });

  // ── Sats Connect

  const satsNetwork = () => ({
    bitcoin: {
      name: { mainnet: 'Mainnet', testnet: 'Testnet', testnet4: 'Testnet4', signet: 'Signet' }[NETWORK],
    },
  });
  // The wallet's one address, for each purpose asked (payment and ordinals
  // alike); a Taproot key as its x-only half.
  const addresses = (accounts, purposes) => {
    const account = accounts[0];
    const asked = Array.isArray(purposes) ? purposes : ['payment', 'ordinals'];
    return asked
      .filter((purpose) => purpose === 'payment' || purpose === 'ordinals')
      .map((purpose) => ({
        address: account.address,
        publicKey: account.addressType === 'p2tr' ? account.publicKey.slice(2) : account.publicKey,
        purpose,
        addressType: account.addressType,
        walletType: 'software',
      }));
  };
  const account = (accounts, purposes) => ({
    id: accounts[0].address,
    addresses: addresses(accounts, purposes),
    walletType: 'software',
    network: satsNetwork(),
  });
  const methods = {
    getInfo: async () => ({
      version: '1',
      platform: 'mobile',
      methods: Object.keys(methods),
      supports: [],
    }),
    wallet_connect: async (params) => account(
      await call('connect', []),
      params && params.addresses,
    ),
    wallet_getAccount: async () => account(await call('getAccounts', [])),
    wallet_disconnect: async () => { await call('disconnect', []); return null; },
    wallet_renouncePermissions: async () => { await call('disconnect', []); return null; },
    wallet_getNetwork: async () => satsNetwork(),
    getAccounts: async (params) => addresses(await call('connect', []), params && params.purposes),
    getAddresses: async (params) => ({
      addresses: addresses(await call('connect', []), params && params.purposes),
      network: satsNetwork(),
    }),
    getBalance: () => call('getBalance', []),
    signPsbt: async (params) => {
      if (!params || typeof params.psbt !== 'string') return invalid('A PSBT is base64');
      const indices = params.signInputs
        ? Object.values(params.signInputs).flat()
        : null;
      const broadcast = params.broadcast === true;
      const signed = await call('signPsbt', [params.psbt, indices, false, broadcast]);
      return broadcast ? { psbt: signed.psbt, txid: signed.txid } : { psbt: signed.psbt };
    },
    signMessage: (params) => {
      if (!params) return invalid('A message names its address');
      return call('signMessage', [params.address, params.message, params.protocol || null]);
    },
    ord_getInscriptions: async (params) => {
      const all = await call('getInscriptions', []);
      const offset = (params && params.offset) || 0;
      const limit = (params && params.limit) || all.length;
      const accounts = await call('getAccounts', []);
      return {
        total: all.length,
        offset,
        limit,
        inscriptions: all.slice(offset, offset + limit).map((inscription) => ({
          inscriptionId: inscription.inscriptionId,
          inscriptionNumber: String(inscription.inscriptionNumber),
          address: accounts[0].address,
          postage: String(inscription.value),
          contentType: inscription.contentType,
          offset: inscription.offset,
          genesisTransaction: inscription.inscriptionId.split('i')[0],
          output: `${inscription.txid}:${inscription.vout}`,
        })),
      };
    },
  };
  const request = async (method, params) => {
    next += 1;
    const id = String(next);
    const handler = Object.prototype.hasOwnProperty.call(methods, method) ? methods[method] : null;
    if (!handler) {
      return { jsonrpc: '2.0', id, error: { code: -32601, message: `Spectra does not offer ${method}` } };
    }
    try {
      return { jsonrpc: '2.0', id, result: await handler(params === undefined ? null : params) };
    } catch (error) {
      return {
        jsonrpc: '2.0',
        id,
        error: { code: error.code || -32603, message: error.info || String(error) },
      };
    }
  };
  const BitcoinProvider = Object.freeze({
    request,
    addListener: () => () => {},
  });
  Object.defineProperty(window, 'SpectraProviders', {
    value: Object.freeze({ BitcoinProvider }),
  });
  if (!window.BitcoinProvider) {
    Object.defineProperty(window, 'BitcoinProvider', { value: BitcoinProvider, configurable: true });
  }
  if (!Array.isArray(window.btc_providers)) window.btc_providers = [];
  window.btc_providers.push({
    id: 'SpectraProviders.BitcoinProvider',
    name: 'Spectra',
    icon: ICON,
    methods: Object.keys(methods),
  });

  // ── Babylon's `window.btcwallet`

  // Errors reject as `Error`s, with core's text.
  const rejecting = (promise) => promise.catch((error) => {
    const thrown = new Error(error.info || String(error));
    thrown.code = error.code;
    throw thrown;
  });
  const first = () => rejecting(call('getAccounts', [])).then((accounts) => accounts[0]);
  const signPsbt = (psbtHex, options) => {
    const asked = options || {};
    const indices = Array.isArray(asked.toSignInputs)
      ? asked.toSignInputs.map((input) => input.index)
      : null;
    return rejecting(call('signPsbt', [psbtHex, indices, asked.autoFinalized !== false, false]))
      .then((signed) => signed.hex);
  };
  const btcwallet = Object.freeze({
    connectWallet: () => rejecting(call('connect', [])).then(() => undefined),
    getAddress: () => first().then((account) => account.address),
    getPublicKeyHex: () => first().then((account) => account.publicKey),
    getNetwork: async () => NETWORK,
    signPsbt,
    signPsbts: async (psbtHexes, options) => {
      const signed = [];
      for (let index = 0; index < psbtHexes.length; index += 1) {
        signed.push(await signPsbt(psbtHexes[index], options && options[index]));
      }
      return signed;
    },
    signMessage: (message, type) => first().then((account) => rejecting(call('signMessage', [
      account.address,
      message,
      type === 'ecdsa' ? 'ECDSA' : 'BIP322',
    ]))).then((signed) => signed.signature),
    getInscriptions: () => rejecting(call('getInscriptions', [])).then((all) => {
      const seen = new Set();
      return all
        .filter((inscription) => {
          const output = `${inscription.txid}:${inscription.vout}`;
          if (seen.has(output)) return false;
          seen.add(output);
          return true;
        })
        .map((inscription) => ({ txid: inscription.txid, vout: inscription.vout }));
    }),
    getWalletProviderName: async () => 'Spectra',
    getWalletProviderIcon: async () => ICON,
    on: () => {},
    off: () => {},
  });
  if (!window.btcwallet) {
    Object.defineProperty(window, 'btcwallet', { value: btcwallet, configurable: true });
  }
})();
