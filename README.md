# Allergen Check

A small app: paste an ingredient list and get a verdict on each ingredient
(FLAG / OK, with the matched allergen terms and why they are flagged), plus a summary of
how many ingredients were flagged and which allergen types were found.

It comes in two forms that share the same Rust matching code:

- **Desktop app:** a single self-contained program for Windows, macOS and Linux. It serves the
  page on `127.0.0.1` only, so nothing is exposed to the network.
- **Web page:** a static folder (`index.html`, `allergen_check.wasm`, `data/`) that runs entirely
  in the browser through WebAssembly. Host it anywhere; ingredient lists never leave the browser.

## Run

```sh
cargo run --release
```

It opens your browser at `http://127.0.0.1:8765/`. Options:

```
-p, --port <PORT>   Port to listen on (default 8765; 0 picks a free port)
-d, --data <DIR>    Load terms.csv and primary.csv from DIR instead of the built-in list
    --no-browser    Don't open a browser window
```

## Packaging

`scripts/package.sh` builds a download for each OS in `dist/`. Each one holds the program, the
editable allergen data in `data/`, and a `README.txt` for the person receiving it:

```sh
scripts/package.sh            # this machine only
scripts/package.sh x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu \
  x86_64-pc-windows-gnu x86_64-apple-darwin aarch64-apple-darwin
```

Cross-building needs `zig` and `cargo install cargo-zigbuild`. The program reads `data/` from
beside itself when that folder is there, so people can edit the list without rebuilding.

`scripts/build-web.sh` builds the web page version into `dist/web/` (and
`dist/allergen-check-<version>-web.zip`). Upload the folder's contents to any static host, such
as GitHub Pages, Netlify or your own web server. It has to be served over `http(s)`: opening
`index.html` straight from disk doesn't work, because browsers block loading the `.wasm` file
from `file://`. To try it locally: `python3 -m http.server -d dist/web`. To change the allergen
list on a hosted copy, replace `data/terms.csv` and `data/primary.csv`; if they are missing,
the page falls back to the list built into the `.wasm` file and says so.

### Releasing

Pushing a version tag builds and publishes everything through `.github/workflows/release.yml`:

```sh
# bump version in Cargo.toml first, e.g. to 0.2.0, then:
git commit -am "Release 0.2.0"
git tag v0.2.0
git push origin main v0.2.0
```

The workflow builds the desktop packages on real Windows, macOS and Linux machines and builds
the web version. It then creates a GitHub Release for the tag with all the archives attached,
and deploys the web version to the repo's GitHub Pages site. The run fails at the start if the
tag doesn't match the `Cargo.toml` version.

One-time setup in the GitHub repo:

1. **Settings → Pages → Build and deployment → Source:** choose "GitHub Actions".
2. **Settings → Environments → github-pages → Deployment branches and tags:** add a tag rule
   `v*`. By default only the main branch may deploy to Pages, so a tag would be refused.

Running the workflow by hand from the Actions tab builds everything as downloadable workflow
artifacts, without making a release or changing the website.

The programs are not code-signed, so Windows SmartScreen and macOS Gatekeeper warn on first
launch; `README.txt` explains how to get past that.

## How matching works

Ported from `example/Ingredient_Allergen_Checker_Compatible.xlsx`, with fixes to its formulas:

- **Splitting:** ingredients are separated by **semicolons or line breaks**. Commas are kept
  as part of the name, because many chemical names contain them
  (e.g. `2-Propenoic acid, ethyl ester`).
- **Matching:** an ingredient is flagged when any known term appears in it as a **whole word**,
  ignoring case and extra spaces. So `Amyl cinnamal` matches `Cinnamal`, but `Isoeugenol`
  does not match `Eugenol`.
- **Every match is reported**, grouped by primary allergen. An ingredient can count toward
  more than one allergen type (e.g. `HEMA/MMA copolymer`).
- **Summary:** ingredients checked, flagged count, flag rate, number of allergen types found,
  and the number of ingredients flagged for each allergen type.

## Allergen data

- `data/terms.csv` has the columns `term, primary allergen`.
- `data/primary.csv` has the columns `primary allergen, notes`.

Both are compiled into the binary as a fallback. To change the list without rebuilding, edit the
`data/` folder next to the program, or copy `data/` elsewhere,
edit it, and run with `--data <dir>`. Every term's primary allergen must exist in `primary.csv`.

Changes from the spreadsheet's data:

- Rows 46–47 held one term split across two rows, which created a fake allergen `4065-45-6)`.
  They are now one term.
- Long descriptive entries were broken into separate names. For example,
  `Benzophenone-3 (Oxybenzone, 2-Hydroxy-4-methoxybenzophenone, CAS 131-57-7)` became four
  terms, and the CAS-number list became one term per number. Before this, they could never match.
