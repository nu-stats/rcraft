# Attribution

Every file under `assets/` needs a row here. `cargo xtask assets` fails the
build when one is missing.

Assets must be original work, public domain or CC0, or openly licensed for
redistribution. Prefer art drawn in code over image files.

| File | Author | Source | Licence |
|---|---|---|---|
| `assets/fonts/noto/NotoSans-Regular.ttf` | The Noto Project Authors | github.com/notofonts/latin-greek-cyrillic, unmodified | SIL Open Font License 1.1 (`assets/fonts/noto/OFL.txt`) |
| `assets/fonts/noto/NotoSans-Bold.ttf` | The Noto Project Authors | github.com/notofonts/latin-greek-cyrillic, unmodified | SIL Open Font License 1.1 |
| `assets/fonts/noto/NotoSans-Italic.ttf` | The Noto Project Authors | github.com/notofonts/latin-greek-cyrillic, unmodified | SIL Open Font License 1.1 |
| `assets/fonts/noto/NotoSansMono-Regular.ttf` | The Noto Project Authors | github.com/notofonts/latin-greek-cyrillic, unmodified | SIL Open Font License 1.1 |
| `assets/fonts/noto/OFL.txt` | The Noto Project Authors | the licence that comes with the fonts | SIL Open Font License 1.1 |
| `assets/fonts/inter/Inter-Regular.ttf` | The Inter Project Authors (Rasmus Andersson) | github.com/rsms/inter release v4.1 (`extras/ttf`), unmodified | SIL Open Font License 1.1 (`assets/fonts/inter/OFL.txt`) |
| `assets/fonts/inter/Inter-SemiBold.ttf` | The Inter Project Authors (Rasmus Andersson) | github.com/rsms/inter release v4.1 (`extras/ttf`), unmodified | SIL Open Font License 1.1 |
| `assets/fonts/inter/OFL.txt` | The Inter Project Authors | the licence that comes with the fonts | SIL Open Font License 1.1 |
| `assets/fonts/cascadia/CascadiaMono-Regular.ttf` | Microsoft Corporation | github.com/microsoft/cascadia-code release v2407.24 (`ttf/static`), unmodified | SIL Open Font License 1.1 (`assets/fonts/cascadia/OFL.txt`) |
| `assets/fonts/cascadia/OFL.txt` | Microsoft Corporation | the licence in the cascadia-code repository at v2407.24 | SIL Open Font License 1.1 |
| `assets/web/coi-serviceworker.js` | Guido Zuidhof and contributors | github.com/gzuidhof/coi-serviceworker v0.1.7 (commit 7b1d2a09), unmodified | MIT (`assets/web/coi-serviceworker.LICENSE`) |
| `assets/web/coi-serviceworker.LICENSE` | Guido Zuidhof | the LICENSE file of that repository at the same commit | MIT |

## Rust libraries for compressed data files

Not assets, but recorded here with their licences, which were checked by hand
(`Cargo.toml` of each, 2026-11-04). All are pure Rust; no C library is built.

| Crate | Used for | Licence |
|---|---|---|
| `flate2` with `miniz_oxide` | gzip and zip deflate (already used by `rpkg`) | MIT OR Apache-2.0 (miniz_oxide: MIT OR Zlib OR Apache-2.0) |
| `lzma-rust2` 0.25 | xz, with its CRC-32, CRC-64 and SHA-256 checks | Apache-2.0 |
| `sha2`, `digest`, `block-buffer`, `crypto-common`, `hybrid-array`, `typenum`, `const-oid`, `cpufeatures` | the xz SHA-256 check (through `lzma-rust2`) | MIT OR Apache-2.0 |
| `ruzstd` 0.8 | Zstandard | MIT |
| `twox-hash` | the Zstandard checksum (through `ruzstd`) | MIT |

The bzip2 decoder (`crates/rdata/src/unpack/bunzip.rs`) is ported from Husky
Explorer's own JavaScript one (MIT OR Apache-2.0, the same project family).
The test files in `crates/rdata/fixtures/unpack/` come from Husky Explorer's
tests, made from made-up text with xz 5.8.3, zstd 1.5.7 and bzip2 1.0.8.

## Fonts in the PDFs RCraft writes

The PDF writer (`crates/report/src/pdf.rs`, P2A.10) compiles in the four
Noto files above and embeds each one it uses, whole and unchanged, in every PDF
it writes, as the Open Font License allows (the fonts may be bundled and
embedded in documents; they are not sold on their own). The licence text is
`assets/fonts/noto/OFL.txt`. The owner said yes to the download on 2026-12-01.

## The window's font

The window (`crates/ui-egui/src/look.rs`) compiles in Inter Regular and
SemiBold, whole and unchanged, and draws its menus, labels and buttons in them,
so RCraft looks the same on Windows, macOS and Linux. The Open Font License
allows bundling the fonts with software; they are not sold on their own. The
licence text is `assets/fonts/inter/OFL.txt`. The owner chose Inter and said
yes to bundling it on 2026-12-05.

Code and R's output use Cascadia Mono Regular, also compiled in whole and
unchanged, so the desktop and the browser edition show the same fixed-width
font. The licence text is `assets/fonts/cascadia/OFL.txt`. The owner said yes
to bundling it on 2026-12-11.

## The browser edition's header helper

`assets/web/coi-serviceworker.js` is the one handwritten JavaScript file in the
project (AGENTS.md, section 3: the owner approved it on 2026-12-21). GitHub
Pages cannot send the two headers webR needs for its interrupting channel
(Stop); this small service worker adds them on the visitor's own browser. It is
MIT-licensed, copied unmodified from the project named above, and
`cargo xtask web` puts it, with its licence text, at the root of the site. It
holds no RCraft code and sends nothing anywhere.
