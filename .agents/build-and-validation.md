# Build and validation

## Windows verification

Run from the repository root. Set `$pokeScratch` to your assigned absolute scratch directory. During parallel work use only your own artifacts and follow the execution's verification scope.

### Rust gates (PowerShell)

```powershell
$env:CARGO_TARGET_DIR = Join-Path $pokeScratch 'cargo-target'
$modernPokeFeatures = @('gen4','gen5','gen6','gen7','gen8','gen9','terastallization','champions','bss')
foreach ($pokeFeature in (@('gen1','gen2','gen3') + $modernPokeFeatures)) {
    cargo test -p poke-engine --no-default-features --features $pokeFeature
    if ($LASTEXITCODE -ne 0) { throw "Singles gate failed for $pokeFeature" }
}
foreach ($pokeFeature in $modernPokeFeatures) {
    cargo test -p poke-engine --no-default-features --features "$pokeFeature,doubles"
    if ($LASTEXITCODE -ne 0) { throw "Doubles gate failed for $pokeFeature" }
}
foreach ($pokeFeature in @('gen1','gen2','gen3')) {
    $pokeDiagnostic = cargo check -p poke-engine --no-default-features --features "$pokeFeature,doubles" 2>&1
    if ($LASTEXITCODE -eq 0 -or ($pokeDiagnostic -join "`n") -notmatch 'only supported for gen4\+') {
        throw "Missing doubles compile_error! for $pokeFeature"
    }
}
cargo fmt -- --check
```

### Golden corpus (Git Bash from PowerShell)

Run it when a change can reach singles. The same scripts run on Linux:
[tests/golden/README.md](../tests/golden/README.md) explains them and how to
update the expected output.

```powershell
$pokeBash = 'C:\Program Files\Git\bin\bash.exe'
& $pokeBash tests/golden/run_golden.sh . "$pokeScratch/golden-target" "$pokeScratch/golden-actual"
if ($LASTEXITCODE -ne 0) { throw 'Singles golden run failed' }
& $pokeBash tests/golden/compare.sh "$pokeScratch/golden-actual"
if ($LASTEXITCODE -ne 0) { throw 'Singles golden differs' }
& $pokeBash tests/golden/run_golden.sh . "$pokeScratch/golden-target" "$pokeScratch/golden-doubles" doubles
if ($LASTEXITCODE -ne 0) { throw 'Doubles-enabled golden run failed' }
& $pokeBash tests/golden/compare.sh "$pokeScratch/golden-doubles"
if ($LASTEXITCODE -ne 0) { throw 'Doubles-enabled golden differs' }
```

### Benchmark (PowerShell)

```powershell
$env:CARGO_TARGET_DIR = Join-Path $pokeScratch 'cargo-target'
$pokeFixture = Join-Path $pokeScratch 'gen9randombattle-lf.txt'
$pokeRows = Get-Content -LiteralPath data/gen9randombattle.txt
[IO.File]::WriteAllText($pokeFixture, ($pokeRows -join "`n"), [Text.UTF8Encoding]::new($false))
cargo run -p poke-engine --release --no-default-features --features gen9 --bin benchmark -- --file-name "$pokeFixture" --iterations 250000 --threads 1
```

### Python bindings (PowerShell)

```powershell
$env:CARGO_TARGET_DIR = Join-Path $pokeScratch 'cargo-target'
$pokeVenv = Join-Path $pokeScratch 'venv'
py -3.13 -m venv $pokeVenv
$env:VIRTUAL_ENV = $pokeVenv
$pokePython = Join-Path $pokeVenv 'Scripts/python.exe'
$pokeMaturin = Join-Path $pokeVenv 'Scripts/maturin.exe'
& $pokePython -m pip install -r poke-engine-py/requirements.txt -r poke-engine-py/requirements-dev.txt
$pokePackageDir = Resolve-Path -LiteralPath poke-engine-py/python/poke_engine
$pokeExistingPyd = @(Get-ChildItem -LiteralPath $pokePackageDir -Filter 'poke_engine*.pyd' -File |
    Select-Object -ExpandProperty FullName)
$pokeBuilds = @(
    @{ Args = @('--features', 'poke-engine/gen4'); ExpectDoubles = '0' },
    @{ Args = @('--no-default-features', '--features', 'champions,doubles'); ExpectDoubles = '1' }
)
try {
    foreach ($pokeBuild in $pokeBuilds) {
        Push-Location poke-engine-py
        try {
            & $pokeMaturin develop @($pokeBuild.Args)
            if ($LASTEXITCODE -ne 0) { throw 'maturin develop failed' }
        } finally {
            Pop-Location
        }
        $env:POKE_ENGINE_EXPECT_DOUBLES = $pokeBuild.ExpectDoubles
        & $pokePython -m pytest -p no:cacheprovider --rootdir=poke-engine-py/python poke-engine-py/python/tests
        if ($LASTEXITCODE -ne 0) { throw 'pytest failed' }
    }
    foreach ($pokeExample in @('doubles_mcts.py', 'doubles_selfplay.py')) {
        & $pokePython (Join-Path 'poke-engine-py/examples' $pokeExample)
        if ($LASTEXITCODE -ne 0) { throw "example $pokeExample failed" }
    }
    & $pokePython -m ruff format --check poke-engine-py
    if ($LASTEXITCODE -ne 0) { throw 'ruff format --check failed' }
} finally {
    Remove-Item Env:POKE_ENGINE_EXPECT_DOUBLES -ErrorAction SilentlyContinue
    Get-ChildItem -LiteralPath $pokePackageDir -Filter 'poke_engine*.pyd' -File |
        Where-Object { $_.FullName -notin $pokeExistingPyd } |
        ForEach-Object { Remove-Item -LiteralPath $_.FullName }
}
```

The singles build skips `test_doubles.py`. With `POKE_ENGINE_EXPECT_DOUBLES=1` those tests run even if the build silently lacks doubles, so a broken doubles build fails instead of skipping. The doubles examples need the doubles build, which is the last one installed.

### Parity comparator (Git Bash)

Run it when a change affects `parity/` or the doubles mechanics of Champions.
[parity.md](parity.md) explains how to work with it and read its results.
[parity/README.md](../parity/README.md) has the requirements, the options and the
meaning of the exit codes.

```bash
node parity/src/setup.ts
cargo fmt --manifest-path parity/bridge/Cargo.toml -- --check
cargo build --release --locked --manifest-path parity/bridge/Cargo.toml
cargo test --release --locked --manifest-path parity/bridge/Cargo.toml
node --test "parity/test/**/*.test.ts"
node parity/src/cli.ts run --battles parity/suites/pr.json --baseline parity/baseline.json --out parity/runs/pr
```

The bridge is built in `parity/bridge/target`, where the comparator looks for it.
With `CARGO_TARGET_DIR` set, give its path in `PARITY_BRIDGE`.

## Makefile

[Makefile](../Makefile) has one target per generation that builds a release
binary, `fmt` to format, and `test`, which runs the Rust gates of every feature,
the `compile_error!` check and pytest for both Python builds. `golden` runs the
golden corpus without doubles (`golden_singles`) and with them
(`golden_doubles`). Its targets expect a POSIX shell.

## CI

[tests.yml](../.github/workflows/tests.yml) runs on Linux for every push and pull
request to `main`. Its `build` job runs `make ci`: it installs the Python
requirements, checks the Rust and Python formatting, and runs the gates of
`test_ci`. Its `golden` job runs `make golden_singles` and `make golden_doubles`
in parallel, outside `make ci`, and fails when the output of any case of the
corpus changes. The workflow runs neither the benchmark nor the Python examples;
run those locally when the change affects them.

When a gate changes, change it here, in the Makefile and in the workflow in the
same commit.

[parity.yml](../.github/workflows/parity.yml) runs the parity gates on Linux for
every pull request and push to `main`, outside `make ci`. It compares the fixed
suite with the executable built by Bun and leaves the report in the job summary
and as an artifact. Pull requests only restore caches; pushes to `main` save
them.

[parity-showdown-update.yml](../.github/workflows/parity-showdown-update.yml)
looks for a new Showdown commit every week, or when it is started by hand, and
opens or updates one pull request. Its logic is in
[update-showdown.ts](../parity/src/update-showdown.ts), which also runs locally:
[Automatic Showdown update](../parity/README.md#automatic-showdown-update).

- Keep the job that runs Showdown without write permission, and the job that
  publishes without third-party code.
- Pin actions by commit and name the version in the step name.
- A new Bun version changes `parity/BUN_VERSION` and `BUN_SHA256` in
  [install-bun](../.github/actions/install-bun/action.yml). The checksum is the one of `bun-linux-x64.zip` in the
  `SHASUMS256.txt` of the Bun release.

## Python reference

Build the published reference after changing the Python API or
[reference.rst](../poke-engine-py/docs/source/reference.rst), with the virtual
environment of the bindings section active and the extension built:

```powershell
& $pokePython -m sphinx -b html poke-engine-py/docs/source (Join-Path $pokeScratch 'sphinx')
```
