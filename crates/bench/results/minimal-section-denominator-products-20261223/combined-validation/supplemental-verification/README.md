# Independent check of the collected receipt

`verify-receipt.py` is separate from the collector. It rereads the whole archive (`archive.log`),
the unpacked copy (`stage.log`), and the failed-attempt, rollback and cleanup folders kept
outside the repository (`external.log`). All three exit 0.

`archive-first-attempt.log` is a packaging filename check that failed. It is not a test, gate or
referee failure, and no gate was discarded or rerun because of it. Every archive member had
already matched the index when an extra check rejected any name containing `attempt1`. It
caught two frozen inputs from the previous milestone and `archive-attempt1.out`, the misfiled
log described in `../history-note.md`. The check was narrowed, and the full pass then
succeeded. Only the corrected script is kept here; the first log quotes the original line.

`sha256.txt` covers these files and `../history-note.md`. They are not in the original archive,
index or `validation.json`, which are unchanged.
