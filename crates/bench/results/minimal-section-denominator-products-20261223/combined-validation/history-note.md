# Validation history: minimal-degree section products

Supplement to `combined-validation/`. Its archive does not contain the folders cited here.
All times are Pacific, December 23, 2026.

- Source: `fee00196e018d0cb0fcd0b066073ee9404f790f9`
- Base: `fdcb404fa452293af738837b1e894b017297f84d`
- Manifest, the same for both attempts: `78f437272548ad3fa0ebb2cc985edb82208dffa27efffdaa4f425ec8c2963e7a`

## Attempt 1: failed, not acceptance

Started 12:28:40, stopped 13:20:42. Free disk space reached the 16 GiB start limit during
`exchange2`, batch 24 of 39. The 23 batches before it had passed. No test, lint or referee
failed. The rest of `exchange2`, the 15 batches after it and all seven import checks never ran.
None of attempt 1's passes or outputs count toward the final result.

Kept outside the repository in
`/Users/amyzhou/.openkernel-evidence/minimal-section-products-attempt1-failed-20261223`
(1,821 files):

| File | SHA-256 |
|---|---|
| `sha256.txt` | `bd5b62a4c9ddbcfa6e0889a97a3f5c4d80246981ef184399a72d3b378dd36d96` |
| `index.json` | `e69459bc823682d9204069ba2b508166a37bb8d3173a306eac1b114980258bdc` |
| `provenance.json` | `d71b690576194ea02783c751087a265ce6cf2053572d9f1c53a0cdd112103ad6` |
| `reset.json` | `70bd69592ad3f88dade35a6f9a7a101fd18e4fa58b3e93554c0c000e3e2e423c` |

## Between attempts

The run's own logs, status files and outputs were removed only after each file matched its
archived copy. Attempt 1 had also installed the built `openkernel` package in the private
Python environment. Its two folders (10 files and two bytecode caches) were moved out, not
deleted. The environment then matched all 969 files in the manifest again.

Kept outside the repository in
`/Users/amyzhou/.openkernel-evidence/minimal-section-products-attempt1-venv-rollback-20261223`:

| File | SHA-256 |
|---|---|
| `receipt.json` | `976e6ecf499b7cb5364874f25906f853549b2d7b6510f17634c7e761384149c1` |
| `before.json` | `0dc314e4a9b5e78bd05592d6922dc9d3730d9ffc79669d104dd82d0b48f2af57` |
| `after.json` | `5761f3151b58d1f33f7132d7a650aac59ff0cb9bf14f8b096f64bce1f6e45c5f` |

## Attempt 2: the validated run

Started 13:46:25 from `core0` and finished 18:23:04, including waits for the shared build lock.
All 39 source batches and all seven import checks ran and passed. The compiler cache was kept;
no earlier batch result or output was reused.

## Earlier cleanup

Before attempt 1, four superseded output folders (12,011 files) were deleted to free space.
Every file first matched its copy in an already published receipt archive. The records are in
`/Users/amyzhou/.openkernel-evidence/minimal-section-products-cleanup-20261223`; `result.json` is
`4010fdc81d653c1b748b62e3e00ff570ba48a4f498b180f92feb4d25bb782475`.

## Filing error in the archive

`harness-negative-selftests/archive-attempt1.out` is not a self-test. It is the short output log
from archiving attempt 1, left in the self-test folder by mistake.
