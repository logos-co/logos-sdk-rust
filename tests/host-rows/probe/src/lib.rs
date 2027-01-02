//! The provider of the rows (`probe_module.cddl`).
#![deny(unsafe_code)]

#[allow(unsafe_code)]
#[rustfmt::skip]
mod generated {
    pub mod probe_module_types;
    pub mod probe_module_provider;
    pub mod probe_module_module;

    pub type Hooks = logos_sdk::provider::SharedHooks<
        probe_module_provider::Runtime<crate::imp::Probe>,
    >;
}

pub use generated::probe_module_module::*;

mod imp {
    use super::generated::probe_module_provider::Provider;
    use super::generated::probe_module_types::probe::*;
    use logos_sdk::failure::{ErrorCode, Failure};
    use logos_sdk::provider::{ModuleInit, Services};
    use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
    use std::thread;
    use std::time::{Duration, Instant};

    #[derive(Debug)]
    pub struct Probe {
        services: Services,
        total: AtomicU64,
    }

    impl Provider for Probe {
        fn init(init: ModuleInit) -> Result<Self, Failure> {
            Ok(Probe { services: init.services, total: AtomicU64::new(0) })
        }

        fn hold(&self, req: HoldRequest) -> Result<HoldResponse, Failure> {
            let end = Instant::now() + Duration::from_millis(u64::from(req.ms));
            while Instant::now() < end {
                if req.heed && self.services.is_cancelled() {
                    return Err(Failure::new(ErrorCode::Cancelled, "the caller gave up"));
                }
                thread::sleep(Duration::from_millis(5));
            }
            Ok(HoldResponse { ms: req.ms })
        }

        fn bump(&self, req: BumpRequest) -> Result<BumpResponse, Failure> {
            let by = u64::from(req.by);
            let total = self.total.fetch_add(by, SeqCst) + by;
            self.services.publish(&BumpedEvent { total })?;
            Ok(BumpResponse { total, pid: std::process::id() })
        }
    }
}
