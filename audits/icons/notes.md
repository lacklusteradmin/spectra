# Icon checks: notes

What each icon check found, newest first. Per-icon data is in [icons.json](icons.json).

## cbBTC's ring, 2026-12-02

Checked: 2026-12-02.

Coinbase's two wrapped assets share one style: a white disc in a #0052FF
ring. `cbeth`'s white disc is r 29.05, 90.8% of the disc, as Coinbase's own
cbETH icon; `cbbtc`, which has no official icon, had r 29.023. It now has r
29.05, and the two rings measure the same width in CoreSVG.

## Chain icon sizes: Avalanche, Kaspa and Babylon, 2026-12-02

Checked: 2026-12-02.

Each candidate was drawn beside the official artwork and the current icon, at
full size and at 40 points among the library on white and #1C1C1E with the
apps' hairline. CoreSVG and Chromium measure the same box for each result.

- `chain/avalanche`: at 95% of the official touch icon's proportion, 72.8% ×
  63.8% of the tile, the mark still looked too large. Of 85%, 80%, 75% and
  70%, the owner chose 85%: 65.1% × 57.1%, its box centred as in the
  official icon.
- `chain/kaspa`: Kaspa has no square icon. The tile stood in for the logo's
  teal blob, but the whole logo sat at 75% of it, its blob in the tile's own
  colour, so only the K showed, at 30.4% × 42.8%: the smallest mark in the
  chain library. The K is now drawn white on the tile by itself. Of the blob
  at 85%, 90% and 100% of the tile, the owner chose 100%: the K is 40.6% ×
  57.1% of the tile, its proportion to the blob in the official logo.
- `chain/babylon`: babylonlabs.io's icon draws its square symbol at 75.0% ×
  72.8%, which filled the tile beside the library. Of 92% (the GitHub
  avatar's proportion), 85% and 80%, the owner chose 80%: 60.0% × 58.2%.

## Structure against the official artwork, 2026-12-01

Checked: 2026-12-01.

All 316 icons were compared with the issuer's own artwork:
- a coin or token with the issuer's round token icon, or its logomark where it has none;
- a chain with the project's own square icon: a brand-kit app icon or avatar, the official GitHub organisation avatar, or the site's touch icon.

For each icon the record in [icons.json](icons.json) holds the official files and their URLs and the anatomy of ours: which layers are the logo, and whether the container colour is part of it, as Bitcoin Gold's gold ring is. It also holds the mark's width, height and offset as a share of the container, measured the same way in CoreSVG for the official file and for ours, the differences, and the owner's decision. For each changed icon it holds the same measurements of the result (`after`), and for a redrawn one the official file used, its SHA-256 and where it came from. Every proposed change was drawn as a candidate and shown beside the current icon and the official artwork, at full size and at 40 points on light and dark backgrounds, before the owner chose.

**Findings.**
- Coin icons: 108 of 224 match the issuer's round token, 52 differ and 60 have no official container to compare. 4 could not be verified, because the official site refused automated access or offers only a 3D render.
- Chain icons: 11 of 92 match the project's own square icon, 58 differ and 23 have none. Most chain icons carried their coin icon's mark and proportions, while the projects' square icons draw the mark at other sizes, colours or variants.

**Wrong or outdated artwork found.**
- `chain/unichain` drew Uniswap's unicorn; Unichain has its own network icon.
- Both Polkadot icons drew the old mark.
- Both Akash icons put Akash Red under the whole mark, which the 2026 brand book forbids ("never used as a full background").
- `chain/optimism` used the OP token icon, which Optimism's brand reserves for avatars and tokens; the chain has its OP Mainnet symbol.
- `crypto/allora` used the ring-and-squid logo instead of the ALLO token's squid.
- `crypto/immutable` used a third-party ring variant.
- Our Filecoin f was the official f stretched 5% wide.
- `crypto/uniswap`'s horn touched the rim.
- `chain/world-chain` lost the logomark's ring on its black tile.

**Decided.**
- 109 icons changed: 20 redrawn from the official artwork, 42 recoloured to it (most also re-laid), and 46 re-laid to the official proportions only. Immutable keeps our symbol's paths, set white on black as its own token draws it, because that token exists only as PNG.
- The owner chose Avalanche's and Dash's chain icons and 1inch's coin icon a step smaller than the official proportion: 95%, 90% and 90% of it.
- Kept as they are:
  - `chain/digibyte`: the official square is the round symbol on white, which the chain library does not draw.
  - `crypto/axieinfinity`: Sky Mavis's own token icon exists only as PNG and is not traced.

**Edges.** About half the library has a container edge that nearly disappears on one app background, with an edge contrast under 1.3. Before the changes, on white, 14 chain and 46 coin icons had a white or very light container; on #1C1C1E, 27 chain and 63 coin icons had a near-black one. Each record in [icons.json](icons.json) holds that contrast as `edge_contrast`. After the changes, 65 icons are under 1.3 on white, 70 on #F2F2F7, 88 on #1C1C1E and 75 on black. The artwork keeps the issuers' colours. Instead, both apps now draw a 0.5-point hairline inside every badge, in the text colour at 8%. The owner chose 8% over 12% from a preview of the whole library on the four backgrounds.

## Layout and letter marks, 2026-11-30

Checked: 2026-11-30.

- Seven marks were re-placed on their disc. A mark is placed by the midpoint of its box and its ink centroid, so a mark heavier at one end does not look high or low: BAT moved up 2.75 of 64, JUST down 1.7, USAT down 1.76, VeChain down 3.5 and right 0.67. Across the 150 coin icons whose mark sits on a plain disc, the median mark spans 66% of the disc on its longer side (quartiles 59% and 71%): LEO now spans 65% (was 71%) and SUI 64% (was 56%). SHIB moved down before it was removed.
- VeChain's and Sui's chain icons carry the same re-placed marks on their tile. Across the chain icons the median mark spans 62.5% of the tile (quartiles 56% and 69%).
- BERA's icon is right: Berachain's brand assets give the bear-and-chains logo it draws. The bear face the 2026-11-27 review called the token's mark is only the icon in Berachain's app token list.
- Meme coins draw the letter mark: SHIB, SNEK, PEPE and FLOKI lost their icons; DOGE keeps its mark, and BTT, NOT and PUMP, which the catalog also tags meme, keep theirs.

## Icon library audit, 2026-11-27

Checked: 2026-11-27.

Each of the 185 icons in `icons/crypto/` at Beta Commit 263 was compared with
the mark its project publishes now: the brand, press or media kit, an official
GitHub media repository, the logo or token icon the official site serves, or
the issuer's token list. web3icons
(`0xa3k5/web3icons@172f57f38fca75007002a4d707e08f33d82ba3a5`) was a reference
only; it lags several rebrands. Every replacement source was downloaded again
and its SHA-256 checked against the one recorded. Each changed icon was
rendered in WebKit (Quick Look) and in CoreSVG (`NSImage`, the renderer behind
spectra-apple's asset catalog) and compared with the official artwork.

**151 icons show their project's current mark. 47 icons change: 40 are redrawn
from the project's current vector artwork, 6 take the colours of an official
icon that exists only as PNG or of a changed palette, and Sun's broken face is
repaired. Four icons stay outdated because no usable vector or no clear token
mark exists. The normalization no longer rewrites curves as arcs, which had
broken the ASI Alliance mark.**

### Evidence

- [Review](icons.json): all 185 icons, with the batch verdict (`current`,
  `outdated`, `wrong`, `unverified`), what ours drew, what the project
  publishes, the pages checked and the outcome.
- [Icon sources](icons.json): for each of the 47 changed icons, the source file
  or zip member, the page it was found on, its terms, its SHA-256 and how it is
  laid on the disc.

### Changed

| Icon | Before | Now |
|---|---|---|
| 1inch | unicorn on navy | the 2025 token icon: black square on white |
| akash | three-piece sign, translucent foot, #db4533 | 2026 solid sign, white on Akash Red #ff4141 |
| apecoin | gorilla with outline, ripples and 9 blur filters (64 KB) | flat white gorilla on #0054fa (3.7 KB) |
| asi | lobes broken into slivers by arc conversion | the mark as published |
| astar | flat white redraw on cyan | the gradient knot (shadows kept, overlay highlights left out) |
| avalanche | #ff394a | #e6212f |
| bat | single-colour triangle on orange | tricolour triangle on white |
| cbeth | white diamond on blue | Coinbase's white disc, blue ring and two-tone diamond |
| celestia | #7a2bf9 | Indigo #5640d1 |
| cetus | white emblem on mint | two-tone emblem on black |
| chainlink | #2a5ada | #0847f7 |
| cosmos | flat atom on lavender | chain-registry ATOM icon on navy |
| cronos | navy hexagon C | gradient ribbon C on #090909 (cronos.com/brand) |
| crv | transform on `<mask>`: CoreSVG drew a different shape (218 KB) | the official logo, same in both renderers (113 KB) |
| crvusd | Curve's CRV torus | crvUSD's white wireframe on green |
| decentraland | flat yellow | full-colour logo |
| digibyte | flat blue disc | blue ring around a navy disc |
| dydx | white X on purple | dark disc with a purple leg |
| ecash | #1355ae | #0074c2 round icon |
| fdusd | 2023 bracket mark | 2024 slanted F on #101010 |
| gmx | white glyph on gradient disc | gradient glyph on #192631 |
| gnosis | teal owl | 2026 purple #3f2acd |
| kaspa | dark K on a teal disc | 2023 teal blob with white K |
| katana | flat navy disc | the token's gradient disc |
| kcs | #24ae8f | #41e6af |
| metis | teal head on black | cyan disc, black head |
| nexo | 3D blue N | 2024 line-N on near-black |
| osmosis | home-made white line flask | the full-colour flask, neck inside the disc |
| paxg | yellow blob | white ring mark on gold #dbba08 |
| pendle | pendulum's bob cut off by the disc | the whole mark |
| plasma | dark green | warm black #251d1d |
| pyusd | blue #0071f3 | Paxos's token logo, white on black |
| qtum | geodesic sphere | 2025 blue chip Q |
| rocketpooleth | tiled texture | smooth disc with lighter ring |
| safe | white symbol on #049f67 | black symbol on green-to-cyan |
| sei | #9e1f19 | Maroon #600014 |
| solana | #cb4ee8 to #10f4b1 | #9945ff to #19fb9b |
| sui | #4da2ff | Sui Blue #298dff |
| sun | right-half face covering the yellow half, art shrunk | split face, rays to the edge |
| synthetix | white S monogram | cyan X on navy |
| tezos | #2e84fd | #0d61ff token |
| thegraph | purple glyph on a white inner disc | white glyph on #6f4cff |
| trustwallet | 2020 outline shield | 2023 half-solid #0500ff shield |
| vechain | #582974 | VeChain Purple #7266ff |
| vtho | blue bolt on black | 2025 purple bolt on #eef3f7 |
| wbeth | grey | Binance's gold |
| zcash | black ring, gold disc, black Z | 2023 yellow #f3b724 disc, white Z |

### Kept

- **Outdated, left as they are:** Polkadot (polkadot.com, now the Polkadot
  app's site, ships a new black-and-white mark and no token icon), Bitcoin SV
  (the BSV Association shows a "BSV" wordmark tile; exchanges keep the gold
  B), SNEK (new mascot, PNG only) and SPX6900 (gold coin, PNG only).
- **Aerodrome is right for the catalog's token.** The catalog lists Aerodrome's
  AERO (`0x940181a94a35a4569e4529a3cdfb74e38fd98631` on Base). Aero, launched
  2026-10-21, is a new AERO that AERO and VELO holders upgrade to; its mark
  belongs to that token.
- **BERA** shares Berachain's network logo; BERA's own token-list icon (PNG) is
  a bear face.
- **Blast and USDB** show Blast's last mark. Blast took its L2 down on
  2026-11-04; blast.io is a fund-recovery page without a logo.
- **WETH** has no issuer; ours matches the icon Uniswap's token list uses.
- Same mark with a small colour difference, not changed: Kava, JUST, TRON,
  Tether Gold, XDC, MegaETH, Pyth, Wrapped Bitcoin, weETH, Uniswap (the brand
  kit's #f50db4 against #ff007a in Uniswap Labs' own token list), ether.fi
  (its site refused automated reads), Shiba Inu (shib.io's redrawn head breaks
  out of the circle) and Walrus (its full-colour variant is PNG only).

### Renderers

- CoreSVG ignores `mix-blend-mode`. Astar's official symbol relies on it: its
  multiply shadows are redrawn as black at the opacity that composites the
  same, and its overlay highlights, which have no such equivalent, are left
  out.
- CoreSVG ignores `transform` on `<mask>`, which SVG does not define; the old
  `crv.svg` relied on it.
- ImageMagick's built-in SVG renderer drops gradients and mask transforms, so
  it is no guide to how an icon looks in the apps.
