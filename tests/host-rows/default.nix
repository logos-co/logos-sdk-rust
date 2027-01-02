# A generated bridge in the real Runtime with its real Capability Authority (rows/src/main.rs). `bundle` is what the rows
# need, and `check` runs them all.
{
  pkgs,
  lcnCommon,
  gen,
  mkLogosRustModule,
  mkLogosRustHostBridge,
  toolchain,
  # The sources of this SDK, of the core and of the Nim SDK.
  sdk,
  logos-core-nim,
  logos-sdk-nim,
  logos-sdk-common,
}:
let
  inherit (pkgs) lib;
  inherit (pkgs.stdenv.hostPlatform) system isDarwin;
  dylib = pkgs.stdenv.hostPlatform.extensions.sharedLibrary;
  core = logos-core-nim.packages.${system};

  # The Runtime's library with `logos.remote.tls-tcp` in it, for the rows with a facade. An app that reaches other
  # machines builds it like this, and one that does not takes core's own package (STANDALONE-APP.md of logos-core-nim).
  runtime =
    let
      name = "liblogos_runtime${dylib}";
      sdkNim = logos-sdk-nim.lib.forSystem system;
      deps =
        logos-sdk-nim.lib.mkDeps {
          inherit pkgs;
          lockFile = "${logos-core-nim}/nimble.lock";
          hashesFile = "${logos-core-nim}/nix/nimble-deps.json";
          overrides = {
            logos_sdk_common = logos-sdk-common;
            logos_sdk = logos-sdk-nim;
          };
        }
        // {
          logos_core = {
            name = "logos_core";
            version = "0.7.0";
            dirName = "logos_core-local";
            src = logos-core-nim;
          };
        };
      nimDerivation = sdkNim.mkNimDerivation {
        inherit (sdkNim) nim;
        inherit deps;
      };
    in
    nimDerivation {
      pname = "liblogos-runtime-in-process-remote";
      version = "0.7.0";
      src = logos-core-nim;
      buildPhase = ''
        runHook preBuild
        nim c --mm:orc --app:lib --nimMainPrefix:liblogos_runtime -d:noSignalHandler -d:lcnInProcessRemote -d:release \
          ${lib.optionalString isDarwin "--passL:-Wl,-install_name,@rpath/${name}"} \
          -o:build/lib/${name} src/liblogos_runtime.nim
        runHook postBuild
      '';
      installPhase = "install -Dm755 build/lib/${name} $out/lib/${name}";
    };

  generated = pkgs.runCommand "host-rows-generated" { nativeBuildInputs = [ lcnCommon gen ]; } ''
    mkdir -p $out/probe $out/orchestrator
    lcn-common describe --out:$out ${./probe_module.cddl}
    logos-sdk-gen render --out $out/probe $out/probe_module.lcnbd
    orchestrator=${logos-core-nim}/src/logos_core/orchestration/config.cddl
    lcn-common describe --configuration:$orchestrator --configuration-root:lcn_orchestrator.config \
      --module:lcn_orchestrator --out:$out
    logos-sdk-gen render --out $out/orchestrator $out/lcn_orchestrator.lcnbd
    cp $orchestrator $out/orchestrator/lcn_orchestrator.cddl
  '';

  bridgeWith =
    binding:
    mkLogosRustHostBridge {
      moduleName = "rows_bridge";
      bindings.probe = {
        description = "${generated}/probe_module.lcnbd";
      }
      // binding;
      runtimeControl = [
        "create_module"
        "list_modules"
        "set_provider_export"
        "start_module"
      ];
    };
  bridge = bridgeWith { };
  farBridge = bridgeWith { reach = "facade"; };

  # The rules for a bridge, and those for one that asks for a method less than the one in the program does.
  rules = pkgs.runCommand "host-rows-rules" { nativeBuildInputs = [ core.lcn-app-config ]; } ''
    mkdir -p $out
    lcn-app-config bridge ${bridge}/rows_bridge.bridge --instance:bridge --local:probe=probe --out:$out/full.cbor
    lcn-app-config bridge ${bridgeWith { methods = [ "bump" ]; }}/rows_bridge.bridge --instance:bridge \
      --local:probe=probe --out:$out/short.cbor
  '';

  srcWith =
    rowsBridge:
    pkgs.runCommand "host-rows-src" { } ''
      cp -r ${
        lib.fileset.toSource {
          root = ./.;
          fileset = lib.fileset.unions [
            ./Cargo.toml
            ./Cargo.lock
            ./probe
            ./rows
          ];
        }
      } $out
      chmod -R u+w $out
      cd $out
      ln -s ${sdk} logos-sdk-rust
      ln -s ${generated}/probe probe/src/generated
      # The guide's own way to a configuration.
      cp ${../../examples/host-app/app/src/config.rs} rows/src/config.rs
      mkdir rows/src/generated
      ln -s ${rowsBridge}/rows_bridge ${generated}/orchestrator/lcn_orchestrator* rows/src/generated/
      printf '%s\n' '#[rustfmt::skip]' 'pub mod lcn_orchestrator_types;' '#[rustfmt::skip]' 'pub mod rows_bridge;' \
        > rows/src/generated/mod.rs
    '';

  probe = mkLogosRustModule {
    pname = "probe-module";
    src = srcWith bridge;
    moduleName = "probe_module";
    cargoExtraArgs = "-p probe-module";
    exportsFile = "${generated}/probe/probe_module.${if isDarwin then "exports" else "map"}";
  };

  program =
    far:
    pkgs.stdenv.mkDerivation {
      name = "host-rows${lib.optionalString far "-far"}";
      src = srcWith (if far then farBridge else bridge);
      nativeBuildInputs = [ toolchain ];
      buildInputs = [ runtime ];
      buildPhase = ''
        runHook preBuild
        export CARGO_HOME=$TMPDIR/cargo-home CARGO_BUILD_JOBS=$NIX_BUILD_CORES
        export RUSTFLAGS="-D warnings -C link-arg=-Wl,-rpath,${runtime}/lib"
        cargo clippy --offline --locked -p rows ${lib.optionalString far "--features far"} -- -D warnings
        cargo build --release --offline --locked -p rows ${lib.optionalString far "--features far"}
        runHook postBuild
      '';
      installPhase = "install -Dm755 target/release/rows $out/bin/rows${lib.optionalString far "-far"}";
    };

  bundle = pkgs.runCommand "host-rows" { nativeBuildInputs = [ pkgs.b3sum ]; } ''
    mkdir -p $out/bin $out/lib
    ln -s ${program false}/bin/rows ${program true}/bin/rows-far ${core.logos-module-host}/bin/logos-module-host \
      ${core.lcn-app-config}/bin/lcn-app-config $out/bin/
    ln -s ${farBridge}/rows_bridge.bridge $out/far.bridge
    ln -s ${probe}/lib/libprobe_module${dylib} $out/lib/
    b3sum --no-names ${probe}/lib/libprobe_module${dylib} > $out/probe.b3
    ln -s ${rules} $out/rules
  '';
  tools = [
    pkgs.b3sum
    pkgs.openssl
  ];
in
{
  inherit runtime;
  # `host-rows [ROW…]`, outside of a build.
  app = pkgs.writeShellApplication {
    name = "host-rows";
    runtimeInputs = tools;
    text = ''exec ${bundle}/bin/rows ${bundle} "$@"'';
  };
  check =
    pkgs.runCommand "logos-sdk-rust-host-rows"
      {
        nativeBuildInputs = tools;
        # The rows with a facade listen on 127.0.0.1.
        __darwinAllowLocalNetworking = true;
      }
      ''
        set -o pipefail
        ${bundle}/bin/rows ${bundle} 2>&1 | tee report.txt
        grep -qx 'ALL GREEN' report.txt
        mkdir -p $out
        cp report.txt $out/
      '';
}
