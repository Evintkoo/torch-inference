> **Warnings, read before any number below.**
>
> 1. **No row is separated.** In six interleaved runs per binary, all 126 rows overlap: none is marked faster, none
>    SLOWER. The tables and charts below therefore support **no old-versus-new claim for any standard row**. The two
>    gains in this iteration rest on two dedicated measurements (next section), not on these tables.
> 2. **44 metrics moved by more than 10% in their medians** (list: `moved-over-10pct.json`). All overlap, so all are
>    **not settled**. They go both ways: E33 CPU 0.72 and E37 CPU 0.73 lower, unload rows up to 1.36 higher.
> 3. **"No regression" is not claimed.** The first three-run batch showed 11 SLOWER rows; an eight-run recheck of those
>    rows found none separated. In the second batch E01 (process start) was SLOWER by 3%, below the 5% `T_REGRESS`;
>    its later recheck (six rounds, rebuilt binaries with the same source) did not separate, so E01 stays not settled. Scaling for this pair was not measured.
> 4. **E68 cannot be judged.** The instrument check separated two byte-identical binaries on that row (ratio 1.45).
> 5. Old is `89114de5` (the engine iteration 1 produced); new is `a5dccea0`. Charts 05–09 (scaling) are not produced.

## Weak points: old, new, result

| Weak point | Old (`89114de5`) | New (`a5dccea0`) | Result | Commits |
|---|---|---|---|---|
| W3: load hashing, CPU of a reload of an asset older than 2 s | 26.37 ms median over 8 runs | 5.17 ms | **−80.4%**; the frozen bar is −80% (`T_DCACHE`). All 8 new runs are below all 8 old runs; a byte-identical copy of the old binary is not separated from it (−0%). Dedicated measurement (`reload/`), not the E16 row | `e61f918e` |
| W3 on the E16 row | 28.5 ms wall, 28.8 ms CPU | 28.5 ms, 28.8 ms (ratios 0.93, 1.01) | **no change, overlap**: the harness loads a fresh copy within 2 s, where reuse is excluded by design. The first load of an asset in a process always hashes | — |
| W4: catalog, E33 CPU / E34 CPU in the same run | 1.53, 1.47, 1.55, 1.60, 1.62, 1.53 (median 1.54) | 1.30, 1.22, 1.23, 1.25, 1.31, 1.33 (median 1.28) | **met** (`T_CATALOG` 1.5): every new ratio is below every old ratio. The price: an out-of-band change to a catalog entry is seen up to 250 ms late | `e61f918e` |
| W4 on E33 alone (CPU per request) | 0.083 ms | 0.060 ms | median ratio 0.72, **overlap: not settled** on its own across six runs | — |
| R1: untouched paths slowed by iteration 1 | — | — | **not shown**: 11 first-batch SLOWER rows (E03, E36, E60, E62, E72–E74 and others) overlapped in the eight-run recheck, the copy as control | — |

## Notes

- Reuse needs the asset's length, mtime, inode and ctime unchanged and the file older than 2 s. After a one-byte
  in-place write, with or without the mtime restored, the next load re-hashes and answers 409 (F3, F4). Disabling the
  cache needs `TORCH_DIGEST_CACHE=false`; `=0` is rejected at start-up like every env boolean.
- Gates for `e61f918e`: fmt, clippy (default, `torchscript`, all features), 424 tests, line coverage 99.31%, bench
  pytest 26 passed. Lint fixes in `9b2c5d96` came after the benchmarked build and change no behaviour.
