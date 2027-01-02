# `lib.mkLogosRustHostBridge`: a host app's bridge, from binding descriptions to Rust sources (DECISIONS G1420, G1421;
# docs/HOST-APP.md).
#
# The sources are a module of the app's own crate, so nothing is compiled here. The app's rules come from the same
# `.bridge` file: `lcn-app-config bridge` of logos-core-nim reads it.
{
  pkgs,
  lcnCommon,
  gen,
}:
let
  inherit (pkgs) lib;
  reaches = [
    "local"
    "facade"
    "open-admission"
  ];

  mkLogosRustHostBridge =
    {
      # The bridge's module, such as `app_bridge`. Its type is `AppBridge`, in the directory `app_bridge`.
      moduleName,
      # The contracts that the app uses, by the name that the app gives each:
      # `counter = { description = ./counter_module.lcnbd; };`. Also `reach` (`local`, `facade`), and `methods` and
      # `events`, lists of names. Without a list the binding takes all of the contract; an empty one takes none.
      bindings,
      # The Runtime Control methods that the app itself calls.
      runtimeControl ? [ ],
      # The path of the SDK in the app's crate, if it is not `::logos_sdk`.
      sdkPath ? null,
    }:
    let
      fail = what: "mkLogosRustHostBridge: ${what}";
      # Each value goes into the build's shell quoted. A comma would end a value of `--bind`, so none holds one.
      plain =
        what: s:
        lib.throwIfNot (builtins.match "[A-Za-z0-9_.-]+" s != null)
          (fail "${what} ${builtins.toJSON s} is not a name")
          s;
      list = what: key: xs: ",${key}=" + lib.concatMapStringsSep "," (plain what) xs;
      keys = [
        "description"
        "reach"
        "methods"
        "events"
      ];
      bind =
        alias: b:
        let
          unknown = lib.subtractLists keys (builtins.attrNames b);
          reach = b.reach or "local";
          file = "in/${plain "the alias" alias}.lcnbd";
        in
        lib.throwIf (unknown != [ ])
          (fail "the binding ${alias} has no ${lib.concatStringsSep ", " unknown}")
          (
            lib.throwIfNot (builtins.elem reach reaches)
              (fail "the reach of ${alias} is one of ${lib.concatStringsSep ", " reaches}, not ${builtins.toJSON reach}")
              {
                inherit alias file;
                description = "${b.description}";
                arg =
                  "--bind:${alias}=${file},reach=${reach}"
                  + lib.optionalString (b ? methods) (list "a method of ${alias}" "methods" b.methods)
                  + lib.optionalString (b ? events) (list "an event of ${alias}" "events" b.events);
              }
          );
      bound = lib.mapAttrsToList bind bindings;
      module = plain "the module's name" moduleName;
      control = lib.concatMapStringsSep "," (plain "the Runtime Control method") runtimeControl;
      args = map (b: b.arg) bound ++ lib.optional (runtimeControl != [ ]) "--runtime-control:${control}";
      given = map (b: "--bind:${b.alias}=${b.file}") bound;
      path = lib.optionals (sdkPath != null) [
        "--sdk-path"
        sdkPath
      ];
    in
    # `<module>/mod.rs` with the contracts' types beside it, and `<module>.bridge` for the rules.
    pkgs.runCommand "${module}-rust-host-bridge"
      {
        nativeBuildInputs = [
          lcnCommon
          gen
        ];
        passthru = {
          inherit moduleName;
        };
      }
      ''
        mkdir -p $out in
        ${lib.concatMapStrings (b: "cp ${lib.escapeShellArg b.description} ${lib.escapeShellArg b.file}\n") bound}
        lcn-common bridge --module:${module} --out:$out ${lib.escapeShellArgs args}
        logos-sdk-gen bridge --out $out/${module} ${lib.escapeShellArgs (path ++ given)} $out/${module}.bridge
      '';
in
{
  inherit mkLogosRustHostBridge;
}
