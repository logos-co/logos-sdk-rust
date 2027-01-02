{
  description = "An app in Rust that contains the Logos Core Runtime, with a module in Rust";

  # The SDK's lock names the core that it was tested with, so the app takes both from there.
  inputs = {
    logos-sdk-rust.url = "github:logos-co/logos-sdk-rust";
    nixpkgs.follows = "logos-sdk-rust/nixpkgs";
  };

  outputs =
    { nixpkgs, logos-sdk-rust, ... }:
    let
      inherit (nixpkgs) lib;
      forAllSystems = lib.genAttrs [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      logos-core-nim = logos-sdk-rust.inputs.logosd-nim.inputs.logos-core-nim;

      forSystem =
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          inherit (pkgs.stdenv.hostPlatform) isDarwin;
          dylib = pkgs.stdenv.hostPlatform.extensions.sharedLibrary;
          common = logos-sdk-rust.inputs.logos-sdk-common.packages.${system};
          core = logos-core-nim.packages.${system};
          runtime = core.liblogos-runtime;

          # From the contracts to Rust.
          generated =
            pkgs.runCommand "host-app-generated"
              {
                nativeBuildInputs = [
                  common.lcn-common
                  logos-sdk-rust.packages.${system}.logos-sdk-gen
                ];
              }
              ''
                mkdir -p $out/counter $out/orchestrator
                lcn-common describe --out:$out ${./contracts/counter_module.cddl}
                logos-sdk-gen render --out $out/counter $out/counter_module.lcnbd

                # The configuration of the core's own orchestrator, for the app's.
                orchestrator=${logos-core-nim}/src/logos_core/orchestration/config.cddl
                lcn-common describe --configuration:$orchestrator \
                  --configuration-root:lcn_orchestrator.config --module:lcn_orchestrator --out:$out
                logos-sdk-gen render --out $out/orchestrator $out/lcn_orchestrator.lcnbd
                cp $orchestrator $out/orchestrator/lcn_orchestrator.cddl
              '';

          # The app's bridge: what it may call, and nothing else. This list makes the code and the rules.
          bridge = logos-sdk-rust.lib.mkLogosRustHostBridge {
            inherit system;
            moduleName = "app_bridge";
            bindings.counter.description = "${generated}/counter_module.lcnbd";
          };
          rules = pkgs.runCommand "host-app-rules" { nativeBuildInputs = [ core.lcn-app-config ]; } ''
            lcn-app-config bridge ${bridge}/app_bridge.bridge --instance:bridge --local:counter=counter --out:$out
          '';

          # Puts everything that is generated, and the SDK, where the crates look for it.
          place = ''
            rm -rf logos-sdk-rust app/src/generated counter/src/generated
            ln -s ${logos-sdk-rust} logos-sdk-rust
            ln -s ${generated}/counter counter/src/generated
            mkdir app/src/generated
            ln -s ${bridge}/app_bridge ${generated}/orchestrator/lcn_orchestrator* app/src/generated/
          '';
          src =
            pkgs.runCommand "host-app-src"
              {
                files = lib.fileset.toSource {
                  root = ./.;
                  fileset = lib.fileset.unions [
                    ./Cargo.toml
                    ./Cargo.lock
                    ./app
                    ./counter
                  ];
                };
              }
              ''
                cp -r $files $out
                chmod -R u+w $out
                cd $out
                ${place}
              '';

          counter = logos-sdk-rust.lib.mkLogosRustModule {
            inherit system src;
            pname = "counter-module";
            moduleName = "counter_module";
            cargoExtraArgs = "-p counter-module";
            exportsFile = "${generated}/counter/counter_module.${if isDarwin then "exports" else "map"}";
            descFile = "${generated}/counter_module.lcnbd";
            lintSrcDir = "counter/src";
          };

          app = pkgs.rustPlatform.buildRustPackage {
            pname = "host-app";
            version = "0.1.0";
            inherit src;
            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [ "--package=host-app" ];
            cargoTestFlags = [ "--package=host-app" ];
            nativeBuildInputs = [ pkgs.b3sum ];
            buildInputs = [ runtime ];
            env.RUSTFLAGS = "-C link-arg=-Wl,-rpath,${runtime}/lib";
            postInstall = ''
              mkdir -p $out/lib $out/share/host-app
              ln -s ${core.logos-module-host}/bin/logos-module-host $out/bin/
              ln -s ${counter}/lib/libcounter_module${dylib} $out/lib/
              ln -s ${rules} $out/share/host-app/bridge.cbor
              b3sum --no-names ${counter}/lib/libcounter_module${dylib} > $out/share/host-app/counter_module.b3
            '';
            meta.mainProgram = "host-app";
          };

          # `cargo` and an editor find in the checkout what the build finds.
          shell = pkgs.mkShell {
            packages = [
              pkgs.cargo
              pkgs.clippy
              pkgs.rustc
              pkgs.rustfmt
            ];
            buildInputs = [ runtime ];
            env.RUSTFLAGS = "-C link-arg=-Wl,-rpath,${runtime}/lib";
            shellHook = place;
          };
        in
        {
          packages = {
            default = app;
            counter-module = counter;
            inherit bridge rules;
          };
          devShells.default = shell;
        };
    in
    {
      packages = forAllSystems (system: (forSystem system).packages);
      devShells = forAllSystems (system: (forSystem system).devShells);
    };
}
