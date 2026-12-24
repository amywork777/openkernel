# Full validation receipt: sweeps round closed paths

**Full evidence archive:** [closed-path-bands-final-20261223-evidence.tar.gz](https://github.com/amywork777/openkernel/releases/download/evidence-closed-path-sweeps-20261223/closed-path-bands-final-20261223-evidence.tar.gz)
(527,934,748 bytes, a GitHub release asset, not in git)

SHA-256 `7ffa04c79d7653bb3f5b988acec36d9d8b828c5076f11e41f9b191b2f0b8b2cd`

```sh
curl -LO https://github.com/amywork777/openkernel/releases/download/evidence-closed-path-sweeps-20261223/closed-path-bands-final-20261223-evidence.tar.gz
shasum -a 256 closed-path-bands-final-20261223-evidence.tar.gz
```

It is one whole file, so there is nothing to join. The link opens once the release is published.
Before that, and for the asset's ids, see [release-asset.json](release-asset.json).

| File | What it is |
| --- | --- |
| `validation.json` | results of the full run, as the collector wrote them |
| `evidence-sha256.json` | hash of each of the 8,001 files in the archive |
| `archive-sha256.json` | the collector's record of the same archive in 11 parts; the parts are not in git |
| `report-index.json` | index of the JSON reports |
| `release-asset.json` | where the archive is, and the check of the uploaded bytes |
| `history-note.md` | history, one correction to `validation.json`, and what still fails |
| `supplemental-verification/` | separate checks of this receipt |

All 40 source batches and seven import checks passed at source
`d738f941abf0cc06ea5d5d37f9c3620250073f27`. The original frozen fixture still **fails, 72/88**;
88/88 belongs to a separate, corrected copy. Closed paths that cross themselves are accepted, and
finding them is the caller's job. Dense samples are not proofs. Read `history-note.md` for the rest.
