# H3, H5, H6 and H7: the runs

One Mac (Apple M4, macOS 26.6.2), 31 December 2026 and 1 January 2027. Nothing was run on Linux or Windows. The scripts
are not in the repository, so these runs cannot be repeated from it alone; the figures below are what they printed.

## H3: offline

Commit afe0889e, release builds. Serve and its engine ran in a sandbox that denied every outbound connection except to the
computer itself; Chrome was sent through a proxy that records and refuses. Every step passed: start, list, load,
classify, detect, activity, logs, API screen, save a setting, restart the engine, add two models of one's own, use them,
unload, delete, and a press on Download, which failed and left the model folder as it was.

Attempts to reach another computer: Serve none, the page none, the engine one (the download that was asked for). Chrome
itself tried Google addresses, as it does on an empty page; the proxy refused them. Not seen: the first start with an
empty model folder, the Neural Engine, a computer with the network off.

## H5: Serve's cost

Commit afe0889e, release builds, ResNet-50, a 28 KB photo, processor. Figures are requests through Serve as a share of
requests sent to the same engine directly. `T_THROUGH` is 90%.

| Method | 1 client | 4 clients |
|---|---|---|
| as planned: 5 rounds of 15 s, order alternating, median | 101.5% (92.1 to 128.0) | **88.5%** (79.9 to 116.0): below `T_THROUGH` |
| 2 s slices alternating, 16 pairs, all slices (median) | 97.5% (97.9) | 101.4% (102.4) |
| 1 s slices alternating, 20 pairs, all slices (median) | | 102.2% (101.2) |

In the planned run the same path varied by a factor of two between rounds, with load up to 8.3. The two finer methods
were set before their results were seen, and after the planned one had failed. A measure that does not depend on the
machine's drift: per answer Serve used about 0.3 ms of processor time and the engine about 94 ms.

## H6: the engine-only download

**Size.** Commit 8a8732f5, built as the release builds it, macOS: 12,994,277 bytes against 12,774,208 for 1.3.0, which is
1.72% more. `T_SIZE` is 2%: about 35 KB are left. Engine commits followed (96b0b2b6, 3b6f5d38).

**Speed and answers.** 1.3.0 and 1.4.0 with the same build settings, 16 pairs of 1 s slices, default preparation, on
battery at load 5 to 6. The commit of the 1.4.0 build was not recorded; it is earlier than 9f87da5b. All 72 answers
(24 photos, three models) were bit-equal.

| Model | 1 client, 4 clients: new as a share of old |
|---|---|
| ResNet-18 | 100.3%, 101.0% |
| MobileNetV4 small | 97.5%, 97.5% |
| ResNet-50 | 102.3%, 95.7% |

For every row the range of the middle half of the paired response-time ratios includes 1.

## H7: foreign pages

**First run, failed** (commit afe0889e). A page of another origin using `<img>`, `<script>`, `<link>`, `<iframe>` or a
`no-cors` GET of `/api/models` was answered 200 and made Serve ask the engine for its list. It could read nothing and
change nothing, but H7 says no request reaches the engine.

**Fix** in 53b390ec: Serve reads `Sec-Fetch-Site`.

**Second run, held** (Serve built from a3e680ca, engine from d15d63d9, Chrome 159). 339 attempts per run, two runs,
from three foreign addresses including a mapped rebound host name: none reached the engine or changed anything. A typed
or bookmarked page, a second tab, a link from another local port and `curl` still worked. Not tried: other browsers, a
real DNS change.
