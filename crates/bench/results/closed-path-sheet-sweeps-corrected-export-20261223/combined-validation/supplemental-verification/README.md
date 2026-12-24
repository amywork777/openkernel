# Independent check of the collected receipt

`verify-receipt.py` shares no code with the collector. All three modes exit 0:

- `archive.log`: every part's size and hash, the joined archive, and every member against the index.
- `stage.log`: the unpacked copy kept outside the repository against the same index.
- `external.log`: the 40 logs against two separate reviews, the retained 72/88 failure, the NumPy
  warnings, and 2,118 STEP files line by line against the previous run's outputs: 2,112 identical
  and 6 with only a timestamp changed. Import-check outputs are left out of that comparison.

`check-only.log` and `collect.log` are the collector's own output. `warnings-probe.py` and its log
belong to the NumPy section of `../history-note.md`.

`release-transfer.log` is the upload of the archive to the GitHub release and the hash of every byte
downloaded back.

The `archive` mode reads the 11 local parts, which are not in git. With only the release asset,
check its hash against `../release-asset.json` and its members against `../evidence-sha256.json`.

`sha256.txt` covers these files and `../README.md`, `../history-note.md`, `../release-asset.json`
and `../.gitignore`. None of them is in the archive.
