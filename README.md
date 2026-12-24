<h1 align="center">Name Drift Ledger</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache-2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>Finds renamed and retired cloud service names, and time-sensitive claims that lack a date or a source.</strong></p>

---

## What it does

Cloud services get renamed and commands get replaced, but scripts and notes keep the old words. `name_drift_ledger` compares your files with a table of changes (old name, new name, date, source link) and reports file, line, column and replacement. It also checks claims you mark as able to go stale. It is exact text and date matching, with no model.

```
cargo build --release
target/release/name_drift_ledger scan --table tables/starter_name_table.json --path your_folder
target/release/name_drift_ledger inventory --table tables/starter_name_table.json --path your_folder
target/release/name_drift_ledger claims --path your_documents --maximum_age_days 365
target/release/name_drift_ledger validate --table tables/starter_name_table.json
```

Options: `--exclude_name NAME` (repeatable), `--evaluation_date 2026-12-24` (default: today, UTC), `--output_format json`, `--out FILE`, `--public_key KEY --signature SIG` (with `--table`).

| Exit code | Meaning |
|---|---|
| 0 | clean |
| 1 | old names, or stale or badly tagged claims |
| 2 | configuration or schema error, including an unreadable table |
| 3 | unreadable input, or nothing readable found |
| 4 | internal error |

## Marking claims and allowing old names

```
The model cannot currently be exported. volatile_claim(as_of=2026-12-01; source=https://example.org/page)
gsutil ls   # name_drift_ignore(shown as the old form)
```

`name_drift_ignore_next_line(reason)` covers the following line. A marker with no reason suppresses nothing. Only marked claims are checked.

## The table

See `schemas/name_table.schema.json`. `tables/starter_name_table.json` holds **6 example entries**, not a complete list: keep your own table. To sign one:

```
openssl genpkey -algorithm ed25519 -out private.pem
openssl pkey -in private.pem -pubout -out public.pem
openssl pkeyutl -sign -rawin -inkey private.pem -in names.json -out names.sig
```

## Cloud storage (optional)

`cargo build --release --features cloud_storage` lets `--table`, `--path` and `--out` be `gs://`, `s3://` or `abfss://` addresses, using each platform's standard credential variables. `STORAGE_EMULATOR_HOST` is for local test emulators only.

| Platform | Status |
|---|---|
| Amazon (`s3://`) | tested against the emulator moto only |
| Azure (`abfss://`) | tested against the emulator Azurite only (blob interface) |
| Google (`gs://`) | read and list tested against fake-gcs-server; **write untested** |

No real cloud was used.

## Tests

`cargo test` runs 25 tests. `EMULATOR_TESTS=1 cargo test --all-features` runs 29 and needs moto on port 5001, fake-gcs-server on 4443, Azurite on 10000, and `curl`.

## What it does not do

It does not rewrite files, track package versions, judge whether a claim is true, or find a name split across two lines. If you only need word substitution in prose, [Vale](https://vale.sh) rules may be enough; for old dated statements see [stalecheck](https://github.com/Allan-Nava/stalecheck).

Design documents are in `docs/`, the paper in `paper/`. License: Apache-2.0.
