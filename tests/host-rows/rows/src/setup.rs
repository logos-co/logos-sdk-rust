//! What a row runs: its configuration, made with the guide's own `config.rs`, and the second Runtime of a facade row.

use crate::config::{self, App, Module, field, list, map, set, text, texts};
use crate::generated::rows_bridge::probe_module_types;
use crate::{Provider, Row};
use logos_sdk::cbor::{self, DecodeOptions, Value, hex, unhex};
use std::error::Error;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

pub type Done<T = ()> = Result<T, Box<dyn Error>>;

/// What was built for the rows (default.nix), and one row's own directory.
#[derive(Clone, Debug)]
pub struct Place {
    pub bundle: PathBuf,
    pub dir: PathBuf,
}

impl Place {
    fn probe(&self, hosted: bool) -> Module<'static> {
        let digest = fs::read_to_string(self.bundle.join("probe.b3")).unwrap();
        Module {
            instance: "probe",
            name: "probe_module",
            library: self.bundle.join(format!("lib/libprobe_module{}", env::consts::DLL_SUFFIX)),
            digest: unhex(digest.trim()).unwrap(),
            contract: probe_module_types::PRIMARY_ROOT,
            hosted,
        }
    }

    /// The configuration of a Runtime in `state`, with these modules.
    fn configure(&self, state: &Path, bridge: &Value, modules: &[Module<'_>]) -> Done<Value> {
        fs::create_dir_all(state)?;
        // The launcher's copy: in a Nix build on Linux the store's files belong to `nobody`, and the Runtime refuses such
        // a Module Host [G264].
        let module_host = &self.dir.parent().ok_or("no parent")?.join("logos-module-host");
        Ok(config::configuration(&App { state, module_host, bridge, modules })?)
    }

    fn tool(&self, program: &str, args: &[String]) -> Done {
        let out = Command::new(program).args(args).output()?;
        if out.status.success() {
            return Ok(());
        }
        Err(format!("{program} {args:?}: {}", String::from_utf8_lossy(&out.stderr)).into())
    }
}

pub fn read(file: &Path) -> Done<Value> {
    let bytes = fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(cbor::decode(&bytes, &DecodeOptions::STRICT)?)
}

fn at<'v>(v: &'v mut Value, path: &[&str]) -> &'v mut Value {
    path.iter().fold(v, |v, key| {
        let Value::Map(entries) = v else { panic!("no map at {key}") };
        &mut entries.iter_mut().find(|(k, _)| k.as_str() == Some(key)).expect(key).1
    })
}

fn add(v: &mut Value, key: &str, value: Value) {
    let Value::Map(entries) = v else { panic!("no map for {key}") };
    entries.push((text(key), value));
}

fn add_rules(cfg: &mut Value, more: Vec<Value>) {
    let rules = at(cfg, &["policy", "policy", "rules"]);
    let mut all = list(rules.clone());
    all.extend(more);
    *rules = set(all);
}

// One Runtime -------------------------------------------------------------------------------------

/// The provider is in the app's own Runtime.
pub fn near(place: &Place, row: &Row) -> Done<Vec<u8>> {
    let mut bridge = read(&place.bundle.join("rules").join(row.rules).with_extension("cbor"))?;
    if !row.discover {
        drop_discover(at(&mut bridge, &["rules"]));
    }
    let probe = place.probe(row.hosted);
    let mut cfg = if row.provider == Provider::Started {
        place.configure(&place.dir, &bridge, &[probe])?
    } else {
        // The orchestrator does not start it. The app does, through the bridge.
        let mut cfg = place.configure(&place.dir, &bridge, &[])?;
        let mut entry = config::library(&probe)?;
        add_rules(&mut cfg, vec![may_start()]);
        if row.provider == Provider::Created {
            // The Runtime names an instance that is created while it runs, so the rules name the provider by its module.
            by_module(at(&mut cfg, &["policy", "policy", "rules"]));
            let Value::Map(fields) = &mut entry else { unreachable!() };
            fields.retain(|(k, _)| !matches!(k.as_str(), Some("instance" | "state_assignment")));
            add(&mut cfg, "declarations", Value::Array(vec![entry]));
        } else {
            let modules = at(&mut cfg, &["modules"]);
            let mut all = list(modules.clone());
            all.push(entry);
            *modules = Value::Array(all);
        }
        cfg
    };
    *at(&mut cfg, &["policy", "policy", "decision_validity_ms"]) = Value::Uint(row.validity_ms);
    Ok(config::encode(&cfg)?)
}

fn may_start() -> Value {
    map([
        ("kind", text("allow")),
        ("subject", map([("instances", texts(["bridge"]))])),
        (
            "scopes",
            set(vec![map([
                ("kind", text("module-execution")),
                ("targets", map([("modules", texts(["probe_module"]))])),
                ("actions", texts(["start"])),
            ])]),
        ),
    ])
}

fn drop_discover(rules: &mut Value) {
    let only = texts(["discover"]);
    let Value::Array(rules) = rules else { panic!("no rules") };
    for rule in rules {
        let scopes = at(rule, &["scopes"]);
        let kept = list(scopes.clone()).into_iter().filter(|s| s.get("actions") != Some(&only));
        *scopes = Value::Array(kept.collect());
    }
}

fn by_module(v: &mut Value) {
    if v.get("instances") == Some(&texts(["probe"])) {
        *v = map([("modules", texts(["probe_module"]))]);
        return;
    }
    match v {
        // Every list of a policy is a set, whose order comes from what is in it.
        Value::Array(items) => {
            items.iter_mut().for_each(by_module);
            *v = set(std::mem::take(items));
        }
        Value::Map(entries) => entries.iter_mut().for_each(|(_, v)| by_module(v)),
        _ => {}
    }
}

// Two Runtimes ------------------------------------------------------------------------------------

/// The provider's Runtime, behind the app's facade.
#[derive(Debug)]
pub struct Far {
    pub port: u16,
    /// Its configuration.
    pub far: PathBuf,
}

/// The app's configuration, and that of the provider's Runtime. Each of the two operators gets from the other what
/// `lcn-app-config` makes for that (APP-BRIDGE.md of logos-core-nim).
pub fn far(place: &Place) -> Done<(Vec<u8>, Far)> {
    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let (app, far) = (place.dir.join("app"), place.dir.join("far"));
    let app_id = Identity::new(place, &app)?;
    let far_id = Identity::new(place, &far)?;
    write(&app.join("trust.cbor"), &far_id.snapshot(1, true))?;
    write(&far.join("trust.cbor"), &app_id.snapshot(1, true))?;
    // The provider's Runtime withdraws its trust in the app, and gives it back.
    write(&far.join("trust-none.cbor"), &app_id.snapshot(2, false))?;
    write(&far.join("trust-again.cbor"), &app_id.snapshot(3, true))?;

    // The provider's side.
    let own = read(&place.bundle.join("rules/full.cbor"))?;
    let mut far_cfg = place.configure(&far, &own, &[place.probe(true)])?;
    let address = map([
        ("transport", text("tls-tcp")),
        ("profile", text("logos.remote.tls-tcp")),
        ("host", text("127.0.0.1")),
        ("port", Value::Uint(u64::from(port))),
    ]);
    let listener = map([
        ("address", address),
        ("enabled", Value::Bool(true)),
        ("runtime_control_enabled", Value::Bool(true)),
    ]);
    remote(&mut far_cfg, &far, &far_id, ("listeners", Value::Array(vec![listener])));
    let file = place.dir.join("far.cbor");
    write(&file, &config::encode(&far_cfg)?)?;
    let tool = place.bundle.join("bin/lcn-app-config");
    let tool = tool.to_str().ok_or("not UTF-8")?;
    let (show, provider) = (|p: &Path| p.display().to_string(), place.dir.join("probe.provider"));
    let out = format!("--out:{}", show(&provider));
    place.tool(tool, &["provider".into(), show(&file), "--instance:probe".into(), out])?;

    // The app's.
    let rules = place.dir.join("bridge.cbor");
    place.tool(
        tool,
        &[
            "bridge".into(),
            show(&place.bundle.join("far.bridge")),
            "--instance:bridge".into(),
            format!("--runtime:{}", app_id.id),
            format!("--facade:probe=probe_module,{}", show(&provider)),
            format!("--out:{}", show(&rules)),
        ],
    )?;
    let bridge = read(&rules)?;
    for operator in list(field(&bridge, "operators")?) {
        for part in ["rules", "optional"] {
            add_rules(&mut far_cfg, list(field(&operator, part)?));
        }
    }
    write(&file, &config::encode(&far_cfg)?)?;
    let mut facades = Vec::new();
    for facade in list(field(&bridge, "facades")?) {
        facades.push(map([
            ("provider", text("remote-probe")),
            ("module", field(&facade, "module")?),
            ("primary_contract", map(config::commitment(probe_module_types::PRIMARY_ROOT))),
            ("target", field(&facade, "target")?),
            ("started", Value::Bool(true)),
        ]));
    }
    let mut cfg = place.configure(&app, &bridge, &[])?;
    remote(&mut cfg, &app, &app_id, ("facades", Value::Array(facades)));
    Ok((config::encode(&cfg)?, Far { port, far: file }))
}

fn remote(cfg: &mut Value, dir: &Path, id: &Identity, more: (&'static str, Value)) {
    let file = |name| text(dir.join(name).to_str().unwrap());
    add(at(cfg, &["runtime"]), "runtime_instance_id", text(&id.id));
    let in_process = map([("key_file", file("key.p8")), ("certificate_file", file("cert.der"))]);
    add(
        cfg,
        "remote",
        map([("snapshot_file", file("trust.cbor")), ("in_process", in_process), more]),
    );
}

/// A Runtime as the other one knows it.
struct Identity {
    id: String,
    certificate: Vec<u8>,
    key: Vec<u8>,
    anchor: String,
}

impl Identity {
    fn new(place: &Place, dir: &Path) -> Done<Identity> {
        fs::create_dir_all(dir)?;
        let mut b = [0u8; 16];
        std::io::Read::read_exact(&mut fs::File::open("/dev/urandom")?, &mut b)?;
        (b[6], b[8]) = (b[6] & 0x0f | 0x40, b[8] & 0x3f | 0x80);
        let h = hex(&b);
        let id = [&h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]].join("-");

        let file = |name: &str| dir.join(name).display().to_string();
        let run = |args: &[&str]| {
            place.tool("openssl", &args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>())
        };
        // The Runtime reads a PKCS#8 that holds the seed alone (RFC 9881).
        run(&[
            "genpkey",
            "-algorithm",
            "ML-DSA-65",
            "-provparam",
            "ml-dsa.output_formats=seed-only",
            "-outform",
            "DER",
            "-out",
            &file("key.p8"),
        ])?;
        let request = format!(
            "[req]\ndistinguished_name=dn\nx509_extensions=ext\nprompt=no\n[dn]\nCN=logos runtime {id}\n\
             [ext]\nkeyUsage=critical,digitalSignature\n"
        );
        fs::write(dir.join("request.cnf"), request)?;
        run(&[
            "req",
            "-x509",
            "-new",
            "-config",
            &file("request.cnf"),
            "-days",
            "30",
            "-key",
            &file("key.p8"),
            "-keyform",
            "DER",
            "-outform",
            "DER",
            "-out",
            &file("cert.der"),
        ])?;
        run(&[
            "pkey",
            "-in",
            &file("key.p8"),
            "-inform",
            "DER",
            "-pubout",
            "-outform",
            "DER",
            "-out",
            &file("key.spki"),
        ])?;
        private(&dir.join("key.p8"))?;
        let out = Command::new("b3sum").args(["--no-names", &file("cert.der")]).output()?;
        Ok(Identity {
            id,
            certificate: fs::read(dir.join("cert.der"))?,
            key: fs::read(dir.join("key.spki"))?,
            anchor: String::from_utf8(out.stdout)?.trim().to_owned(),
        })
    }

    /// What the other Runtime trusts, in its revision `revision`. A Runtime takes no snapshot that leaves out one it has
    /// enrolled, so a withdrawn enrollment is there as such.
    fn snapshot(&self, revision: u64, active: bool) -> Vec<u8> {
        let mut record = vec![
            ("runtime_instance_id", text(&self.id)),
            ("revision", Value::Uint(revision)),
            ("status", text(if active { "active" } else { "revoked" })),
        ];
        let (mut anchors, mut keys) = (Vec::new(), Vec::new());
        if active {
            record.push(("anchor", text(&self.anchor)));
            keys.push(Value::Bytes(self.key.clone()));
            let certificate = Value::Bytes(self.certificate.clone());
            anchors.push(map([("id", text(&self.anchor)), ("certificate", certificate)]));
        }
        record.push(("keys", Value::Array(keys)));
        config::encode(&map([
            ("kind", text("snapshot")),
            ("revision", Value::Uint(revision)),
            ("anchors", Value::Array(anchors)),
            ("records", Value::Array(vec![map(record)])),
        ]))
        .unwrap()
    }
}

/// A file that its owner alone may read.
fn write(file: &Path, bytes: &[u8]) -> Done {
    fs::write(file, bytes)?;
    private(file)
}

fn private(file: &Path) -> Done {
    use std::os::unix::fs::PermissionsExt;
    Ok(fs::set_permissions(file, fs::Permissions::from_mode(0o600))?)
}
