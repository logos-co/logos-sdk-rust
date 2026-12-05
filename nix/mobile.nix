# Phones (mobile plan M1.8): a module built for Android with logos-sdk-common's NDK, `android-ndk`
# (DECISIONS I46: API 33, both ABIs), in a derivation, and for iOS by an app that runs
# the host's Xcode (I47: iOS 15.0; D31, Xcode is not pinned). `mkLogosRustModule` calls these when
# it is given a `target`. Each library passes logos-sdk-common's audit of a library for a phone,
# `mobile-audit` (DECISIONS G910), in place of `logos-module-check`, which audits a desktop library.
{
  pkgs,
  # The SDK's toolchain; this file adds the `std` of the targets this host builds for.
  rustToolchain,
  # logos-sdk-common's `android-ndk`, the NDK alone; null where it has none (every host but x86_64
  # Linux).
  androidNdk,
  mobileAudit,
  logosRustLint,
}:
let
  inherit (pkgs) lib;

  # [G900] What a module library on a phone has no use for: G900's list for core's library, as G910
  # gives it. A phone's process maps no module library at run time and starts no program. Rust's
  # `std` itself references some of them (iOS: dlopen, dlsym, fork, execvp, posix_spawn*; Android:
  # fork, execvp), so a module that uses those parts of `std` is refused, naming the symbol.
  refuse = map (s: "--refuse=${s}") [
    "dlopen"
    "android_dlopen_ext"
    "dlsym"
    "dlvsym"
    "posix_spawn*"
    "fork"
    "vfork"
    "exec*"
    "fexecve"
    "system"
    "popen"
  ];

  # Android: API 33 (I46), as logos-sdk-common's suites and core's library.
  minApi = "33";
  # androidenv's layout: the NDK package keeps the SDK's directory tree.
  ndkLlvm = "${androidNdk}/libexec/android-sdk/ndk-bundle/toolchains/llvm/prebuilt/linux-x86_64";
  android = {
    x86_64-linux-android.abi = "x86_64";
    aarch64-linux-android.abi = "arm64";
  };

  # iOS 15.0 (I47): arm64 devices and the arm64 simulator, as core's framework (G910) and the suites
  # (I47) are built. Not `x86_64-apple-ios`: G910's audit reads arm64 alone, and no Runtime is built for
  # the x86_64 simulator, so nothing could link the library. [IMPL]
  minIos = "15.0";
  ios = {
    aarch64-apple-ios = {
      sdk = "iphoneos";
      platform = "ios";
    };
    aarch64-apple-ios-sim = {
      sdk = "iphonesimulator";
      platform = "ios-simulator";
    };
  };

  # An async module's `_MODULE_async_api` symbol, which the audit then requires the library to export.
  # Only the module's list decides what the linker exports, so the list must carry it: logos-sdk-gen
  # renders it there with `--async-api`.
  allowExport = symbol: lib.optional (symbol != null) "--allow-export=${symbol}";

  # The targets this host builds a module for, decided by the host alone: the NDK is read only where
  # an Android library is evaluated, so a logos-sdk-common without `android-ndk` fails those and no
  # other output (a flake that uses this one's desktop outputs on x86_64 Linux keeps working).
  targets =
    lib.optionals (pkgs.stdenv.hostPlatform.system == "x86_64-linux") (lib.attrNames android)
    ++ lib.optionals pkgs.stdenv.hostPlatform.isDarwin (lib.attrNames ios);
  # [IMPL] The same release, with those targets' `std` from the pinned rust-overlay. Phone libraries are
  # built with it alone: the MSRV is not shown for them.
  toolchain = rustToolchain.override { inherit targets; };

  # Cargo's name for a target in an environment variable.
  envName = target: lib.toUpper (builtins.replaceStrings [ "-" ] [ "_" ] target);
  # The cc crate's: a C compiler for the target, which a dependency's build script calls (zstd-sys
  # under rln's sled, mobile plan M2.3).
  ccName = target: builtins.replaceStrings [ "-" ] [ "_" ] target;

  # The output directory of a Cargo profile.
  profileDir = profile: if profile == "dev" then "debug" else profile;

  # [G784; mobile plan M2.3] A phone's process is the app's, so a module's library must unwind: a
  # panic it does not catch would end the app. The profile is read from rustc itself, `--print=cfg`
  # under the same profile, target and flags as the build: a profile Cargo does not apply, or one that
  # inherits `panic = "abort"`, fails here and not in silence. The cfg goes to `panic.txt`.
  panicCheck = ''
    panic_check() { # panic_check PROFILE FILE CARGO-ARG...
      local profile=$1 file=$2
      shift 2
      cargo rustc --lib --profile "$profile" --offline --locked "$@" -- --print=cfg >"$file.cfg"
      if ! grep -qx 'panic="unwind"' "$file.cfg"; then
        echo "mobile: under the profile $profile rustc says $(grep '^panic=' "$file.cfg" || echo 'no panic'):" \
          "a phone's library must unwind (G784), so its profile sets panic = \"unwind\"" >&2
        return 1
      fi
      grep '^panic=' "$file.cfg" >"$file"
      rm "$file.cfg"
      echo "mobile: profile $profile, rustc's $(cat "$file")"
    }
  '';

  # [IMPL] The crates a lock names, vendored, and the Cargo configuration that reads them in place of
  # their sources: importCargoLock's own, with its directory made absolute, for `$CARGO_HOME`.
  vendorConfig =
    cargoLock:
    let
      vendor = pkgs.rustPlatform.importCargoLock cargoLock;
    in
    pkgs.runCommand "cargo-vendor-config.toml" { } ''
      sed 's|"cargo-vendor-dir"|"${vendor}"|' ${vendor}/.cargo/config.toml >$out
      grep -q '"${vendor}"' $out
    '';

  lint =
    {
      lintSrcDir,
      allowLintFiles,
    }:
    lib.optionalString (lintSrcDir != null) ''
      ${lib.getExe logosRustLint} ${lintSrcDir} ${
        lib.concatMapStringsSep " " (f: "--allow-file ${lib.escapeShellArg f}") allowLintFiles
      }
    '';

  androidModule =
    {
      pname,
      version,
      src,
      libName,
      exportsFile,
      target,
      asyncApiSymbol,
      cargoExtraArgs,
      lintSrcDir,
      allowLintFiles,
      profile,
      tests,
      vendorConfig,
    }:
    let
      inherit (android.${target}) abi;
      # The NDK's clang for the target at the lowest API level, as its own wrapper scripts call it,
      # without rustc's own version script: only `exportsFile` decides what the library exports
      # (as the host build's `logos-rust-cc`).
      linker = pkgs.writeShellScript "logos-rust-${target}-cc" ''
        args=()
        for a in "$@"; do
          case "$a" in
            -Wl,--version-script=*/list) continue ;;
          esac
          args+=("$a")
        done
        exec ${ndkLlvm}/bin/clang --target=${target}${minApi} "''${args[@]}"
      '';
      # The same clang for a dependency's C sources (the cc crate), with its archiver. [IMPL]
      cc = pkgs.writeShellScript "logos-cc-${target}" ''
        exec ${ndkLlvm}/bin/clang --target=${target}${minApi} "$@"
      '';
      lib' = "lib${libName}.so";
      out' = "target/${target}/${profileDir profile}";
      # What the library's build and its tests' share: the toolchain, the vendored crates, the linker
      # and the C compiler.
      setup = ''
        set -o pipefail
        export CARGO_HOME=$TMPDIR/cargo-home
        export CARGO_BUILD_JOBS=$NIX_BUILD_CORES
        export CARGO_TARGET_DIR=target
        export CARGO_TARGET_${envName target}_LINKER=${linker}
        export CC_${ccName target}=${cc} AR_${ccName target}=${ndkLlvm}/bin/llvm-ar
      ''
      + lib.optionalString (vendorConfig != null) ''
        mkdir -p "$CARGO_HOME"
        cp ${vendorConfig} "$CARGO_HOME/config.toml"
      '';
      testBuild = pkgs.stdenv.mkDerivation {
        pname = "${pname}-${target}-tests";
        inherit version src;
        nativeBuildInputs = [
          toolchain
          pkgs.jq
        ];
        buildPhase = ''
          runHook preBuild
          ${setup}
          # A test is a program, so the library's link arguments (its list and SONAME) stay out.
          export RUSTFLAGS="-D warnings -C link-arg=-Wl,-z,max-page-size=16384"
          cargo test --no-run --profile ${profile} --offline --locked --target ${target} \
            --message-format=json-render-diagnostics ${cargoExtraArgs} >tests.json
          runHook postBuild
        '';
        installPhase = ''
          runHook preInstall
          mkdir -p $out/bin
          jq -r 'select(.reason == "compiler-artifact" and .profile.test and .executable != null)
            | "\(.target.name) \(.executable)"' tests.json | while read -r name exe; do
            if [ -e "$out/bin/$name" ]; then
              echo "mobile: two tests named $name" >&2
              exit 1
            fi
            install -Dm755 "$exe" "$out/bin/$name"
          done
          [ -n "$(ls $out/bin)" ] || { echo "mobile: the crate has no test" >&2; exit 1; }
          runHook postInstall
        '';
        dontFixup = true;
        passthru = { inherit target profile; };
      };
    in
    pkgs.stdenv.mkDerivation {
      pname = "${pname}-${target}";
      inherit version src;
      nativeBuildInputs = [ toolchain ];
      buildPhase = ''
        runHook preBuild
        ${setup}
        export RUSTFLAGS="-D warnings"
        # [IMPL] As on Linux (-z defs), with the module's own list and SONAME, and 16 KiB pages, which
        # an Android 15 device with 16 KiB pages needs; the NDK's own default since r28. Given to the
        # module's crate alone (`cargo rustc`): a dependency that is a `cdylib` too (zerokit's `rln`
        # under rln_module) links its own library, which has none of the module's symbols.
        cargo rustc --lib --profile ${profile} --offline --locked --target ${target} ${cargoExtraArgs} -- \
          --print=link-args -C link-arg=-Wl,-z,defs -C link-arg=-Wl,--version-script=${exportsFile} \
          -C link-arg=-Wl,-soname,${lib'} -C link-arg=-Wl,-z,max-page-size=16384 2>&1 | tee build.log
        ${panicCheck}
        panic_check ${profile} panic.txt --target ${target} ${cargoExtraArgs}
        runHook postBuild
      '';
      doCheck = true;
      checkPhase = ''
        runHook preCheck
        set -o pipefail
        ${lib.getExe mobileAudit} --platform android-${abi} \
          --platform-libs ${ndkLlvm}/sysroot/usr/lib/${target}/${minApi} \
          ${lib.escapeShellArgs (refuse ++ allowExport asyncApiSymbol)} --exports ${exportsFile} \
          ${out'}/${lib'} | tee audit.txt
        ${lint { inherit lintSrcDir allowLintFiles; }}
        runHook postCheck
      '';
      installPhase = ''
        runHook preInstall
        install -Dm755 -t $out/lib ${out'}/${lib'}
        cp build.log audit.txt panic.txt $out/
        runHook postInstall
      '';
      # The host's strip and patchelf have no business with Android libraries.
      dontFixup = true;
      passthru = {
        inherit target profile;
        conformCheck = { };
      }
      // lib.optionalAttrs tests { tests = testBuild; };
    };

  # Xcode's clang (the app finds it when it runs) without rustc's own export list, which rustc passes
  # as `-Wl,-exported_symbols_list` and then `-Wl,<dir>/list`: ld64 exports the union of its lists,
  # so rustc's would let a dependency's `#[no_mangle]` symbols out beside the module's. Only
  # `exportsFile` decides, as on Linux and Android. [IMPL]
  iosLinker = pkgs.writeShellScript "logos-rust-ios-cc" ''
    args=()
    while [ $# -gt 0 ]; do
      if [ "$1" = -Wl,-exported_symbols_list ] && [ $# -gt 1 ]; then
        case "$2" in
          -Wl,*/list)
            shift 2
            continue
            ;;
        esac
      fi
      args+=("$1")
      shift
    done
    exec "$LOGOS_RUST_IOS_CLANG" "''${args[@]}"
  '';

  # The app's body is nix/build-ios-module.sh; the app writes DIR/lib<libName>.dylib, or with
  # `mode = "tests"` the crate's tests, DIR/<test>.
  iosApp =
    {
      pname,
      src,
      libName,
      exportsFile,
      target,
      asyncApiSymbol,
      cargoExtraArgs,
      lintSrcDir,
      allowLintFiles,
      profile,
      vendorConfig,
      mode,
      extraPassthru,
    }:
    pkgs.writeShellApplication {
      name = "build-ios-${pname}-${target}${lib.optionalString (mode == "tests") "-tests"}";
      runtimeInputs = [
        toolchain
        mobileAudit
        pkgs.coreutils
        pkgs.gnugrep
        pkgs.jq
      ];
      text = ''
        mode=${mode}
        src=${src}
        target=${target}
        envName=${envName target}
        ccName=${ccName target}
        sdk=${ios.${target}.sdk}
        platform=${ios.${target}.platform}
        minIos=${minIos}
        linker=${iosLinker}
        libName=${libName}
        exportsFile=${exportsFile}
        profile=${profile}
        profileDir=${profileDir profile}
        vendorConfig=${if vendorConfig == null then "" else vendorConfig}
        auditArgs=(${lib.escapeShellArgs (refuse ++ allowExport asyncApiSymbol)})
        cargoArgs=(${cargoExtraArgs})
        # The script runs it before the build: it reads sources alone. Its status is the lint's.
        lintSources() {
          ${if lintSrcDir == null then ":" else lint { inherit lintSrcDir allowLintFiles; }}
        }
        ${panicCheck}
        ${builtins.readFile ./build-ios-module.sh}
      '';
      passthru = {
        inherit target profile;
        conformCheck = { };
      }
      // extraPassthru;
    };
  iosModule =
    args@{ tests, ... }:
    let
      app =
        mode: extraPassthru:
        iosApp ((builtins.removeAttrs args [ "tests" "version" ]) // { inherit mode extraPassthru; });
    in
    app "library" (lib.optionalAttrs tests { tests = app "tests" { }; });
in
{
  inherit targets toolchain vendorConfig;
  androidTargets = lib.attrNames android;
  iosTargets = lib.attrNames ios;
  module =
    args:
    if android ? ${args.target} then
      if androidNdk == null then
        throw "mkLogosRustModule: target ${args.target} needs logos-sdk-common's android-ndk, which x86_64 Linux alone has"
      else
        androidModule args
    else if ios ? ${args.target} then
      if !pkgs.stdenv.hostPlatform.isDarwin then
        throw "mkLogosRustModule: target ${args.target} is built by an app on a Mac with Xcode"
      else
        iosModule args
    else
      throw "mkLogosRustModule: no target ${args.target}; the targets are ${
        lib.concatStringsSep ", " (lib.attrNames android ++ lib.attrNames ios)
      }";
}
