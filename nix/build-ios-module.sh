# The body of the apps mkLogosRustModule gives for an iOS target (nix/mobile.nix sets mode, src,
# target, envName, ccName, sdk, platform, minIos, linker, libName, exportsFile, profile, profileDir,
# vendorConfig, auditArgs and cargoArgs, and defines lintSources and panic_check). Needs Xcode, which
# Nix does not pin (D31, I47): the library is built when the app runs. It carries no signature of
# its own beyond what the linker adds: the app that embeds it signs it.
#
# Usage: <app> [DIR]   mode `library`: writes DIR/lib<libName>.dylib, DIR/build.log, DIR/panic.txt
# and DIR/audit.txt (default build/ios/<target>). A library that fails the lint, the build, the
# profile's panic check or the audit is not written. Mode `tests`: writes the crate's tests built for
# the target under the same profile, DIR/<test> (default build/ios/<target>-tests), and nothing else.

if [ "$mode" = tests ]; then
  mkdir -p "${1:-build/ios/$target-tests}"
  out=$(cd "${1:-build/ios/$target-tests}" && pwd)
else
  mkdir -p "${1:-build/ios/$target}"
  out=$(cd "${1:-build/ios/$target}" && pwd)
  # What an earlier run left must not stand beside this run's log.
  rm -f "$out/lib$libName.dylib" "$out/build.log" "$out/audit.txt" "$out/panic.txt"

  # logos-rust-lint on the module's sources, when it gives lintSrcDir; it reads sources alone.
  if ! lintSources; then
    echo "build-ios: logos-rust-lint refused the sources, so lib$libName.dylib is not built" >&2
    exit 1
  fi
fi

# A Nix shell's DEVELOPER_DIR, SDKROOT and deployment target name Nix's macOS SDK, where no iOS SDK
# is; and its `xcrun` may be xcbuild's. Xcode's, from any caller's environment.
unset DEVELOPER_DIR SDKROOT MACOSX_DEPLOYMENT_TARGET
if ! clang=$(/usr/bin/xcrun --sdk "$sdk" -f clang 2>/dev/null) ||
  ! ar=$(/usr/bin/xcrun --sdk "$sdk" -f ar 2>/dev/null) ||
  ! sysroot=$(/usr/bin/xcrun --sdk "$sdk" --show-sdk-path 2>/dev/null); then
  echo "build-ios: no $sdk SDK; install Xcode and select it with xcode-select" >&2
  exit 1
fi

work=$(mktemp -d "${TMPDIR:-/tmp}/lcn-ios-rust-XXXXXX")
trap 'rm -rf "$work"' EXIT
cp -R "$src" "$work/src"
chmod -R u+w "$work/src"

export CARGO_HOME=$work/cargo-home CARGO_TARGET_DIR=$work/target
if [ -n "$vendorConfig" ]; then
  mkdir -p "$CARGO_HOME"
  cp "$vendorConfig" "$CARGO_HOME/config.toml"
fi
export "CARGO_TARGET_${envName}_LINKER=$linker" LOGOS_RUST_IOS_CLANG=$clang
# Xcode's clang and archiver for a dependency's C sources (the cc crate adds the target and the SDK).
export "CC_${ccName}=$clang" "AR_${ccName}=$ar"
# rustc takes the SDK and the deployment target from these, for the device and the simulator alike.
export SDKROOT=$sysroot IPHONEOS_DEPLOYMENT_TARGET=$minIos

if [ "$mode" = tests ]; then
  # A test is a program, so the library's link arguments (its list and install name) stay out.
  export RUSTFLAGS="-D warnings"
  (cd "$work/src" && cargo test --no-run --profile "$profile" --offline --locked --target "$target" \
    --message-format=json-render-diagnostics "${cargoArgs[@]}") >"$work/tests.json"
  jq -r 'select(.reason == "compiler-artifact" and .profile.test and .executable != null)
    | "\(.target.name) \(.executable)"' "$work/tests.json" >"$work/tests.txt"
  if [ ! -s "$work/tests.txt" ]; then
    echo "build-ios: the crate has no test" >&2
    exit 1
  fi
  while read -r name exe; do
    install -m755 "$exe" "$out/$name"
    echo "build-ios: $out/$name"
  done <"$work/tests.txt"
  exit 0
fi

# The module's own export list, and an install name under @rpath/ (G910's audit): whatever embeds the
# library finds it through its run paths. [IMPL] `-dead_strip_dylibs` drops unused `LC_LOAD_DYLIB`
# entries (e.g. `/usr/lib/libiconv.2.dylib`, which `libc` 0.2 unconditionally adds on Apple targets
# via `#[link(name = "iconv")]` even when nothing calls `iconv`). Given to the module's crate alone
# (`cargo rustc`): a dependency that is a `cdylib` too (zerokit's `rln` under rln_module) links its
# own library, which has none of the module's symbols.
export RUSTFLAGS="-D warnings"
(cd "$work/src" && cargo rustc --lib --profile "$profile" --offline --locked --target "$target" \
  "${cargoArgs[@]}" -- --print=link-args -C "link-arg=-Wl,-exported_symbols_list,$exportsFile" \
  -C "link-arg=-Wl,-install_name,@rpath/lib$libName.dylib" \
  -C "link-arg=-Wl,-dead_strip_dylibs") 2>&1 | tee "$out/build.log"
if ! (cd "$work/src" && panic_check "$profile" "$work/panic.txt" --target "$target" "${cargoArgs[@]}"); then
  echo "build-ios: lib$libName.dylib is not written" >&2
  exit 1
fi

# Audited where it was built; only a library that passes reaches DIR. The audit's faults go to
# standard error, so both streams go to audit.txt.
lib=$work/target/$target/$profileDir/lib$libName.dylib
if ! mobile-audit --platform "$platform" "${auditArgs[@]}" --exports "$exportsFile" "$lib" 2>&1 |
  sed "s|^$lib:|$out/lib$libName.dylib:|" | tee "$out/audit.txt"; then
  echo "build-ios: the audit refused lib$libName.dylib, so it is not written to $out" >&2
  exit 1
fi
cp "$work/panic.txt" "$out/panic.txt"
install -m755 "$lib" "$out/"
