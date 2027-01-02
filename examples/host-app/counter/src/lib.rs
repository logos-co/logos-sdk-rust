#![deny(unsafe_code)]

#[allow(unsafe_code)]
#[rustfmt::skip]
mod generated {
    pub mod counter_module_types;
    pub mod counter_module_provider;
    pub mod counter_module_module;

    pub type Hooks = logos_sdk::provider::SharedHooks<
        counter_module_provider::Runtime<crate::imp::Counter>,
    >;
}

pub use generated::counter_module_module::*;

#[forbid(unsafe_code)]
mod imp {
    use super::generated::counter_module_provider::Provider;
    use super::generated::counter_module_types::counter::{
        GetRequest, GetResponse, IncrementRequest, IncrementResponse, TickedEvent,
    };
    use logos_sdk::failure::{ErrorCode, Failure};
    use logos_sdk::provider::{ModuleInit, Services};
    use logos_sdk::typed::BoundedText;
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    #[derive(Debug)]
    pub struct Counter {
        services: Services,
        totals: Mutex<BTreeMap<BoundedText<1, 64>, u64>>,
    }

    impl Provider for Counter {
        fn init(init: ModuleInit) -> Result<Self, Failure> {
            Ok(Self { services: init.services, totals: Mutex::new(BTreeMap::new()) })
        }

        fn increment(&self, req: IncrementRequest) -> Result<IncrementResponse, Failure> {
            if req.step == 0 {
                return Err(Failure::new(ErrorCode::InvalidParams, "step must be positive"));
            }
            // Drop the lock before publishing so direct subscribers may safely re-enter.
            let next = {
                let mut totals =
                    self.totals.lock().map_err(|_| Failure::module("counter mutex poisoned"))?;
                let entry = totals.entry(req.key.clone()).or_insert(0);
                *entry = entry.saturating_add(req.step);
                *entry
            };
            let _ = self.services.publish(&TickedEvent { key: req.key.clone(), total: next });
            Ok(IncrementResponse { key: req.key, total: next })
        }

        fn get(&self, req: GetRequest) -> Result<GetResponse, Failure> {
            let total = {
                let totals =
                    self.totals.lock().map_err(|_| Failure::module("counter mutex poisoned"))?;
                totals.get(&req.key).copied().unwrap_or(0)
            };
            Ok(GetResponse { key: req.key, total })
        }
    }
}
