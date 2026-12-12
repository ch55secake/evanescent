use std::{future::Future, time::Duration};

use k8s_openapi::{
    api::coordination::v1::{Lease, LeaseSpec},
    apimachinery::pkg::apis::meta::v1::MicroTime,
    jiff::Timestamp,
};
use kube::{Api, ResourceExt, api::PostParams};
use thiserror::Error;
use tokio::time::{Instant, sleep, sleep_until, timeout, timeout_at};

const NAME: &str = "evanescent-controller";
const LEASE_SECONDS: i32 = 24;
const RENEW_DEADLINE: Duration = Duration::from_secs(10);
const INTERVAL: Duration = Duration::from_secs(2);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Error)]
#[error("lost the controller's leadership lease")]
pub struct LeadershipLost;

pub async fn run(
    leases: Api<Lease>,
    identity: &str,
    controller: impl Future<Output = ()>,
) -> Result<(), LeadershipLost> {
    let mut observation = Observation::default();
    let acquired = loop {
        let started = Instant::now();
        match timeout(
            REQUEST_TIMEOUT,
            acquire(&leases, identity, &mut observation),
        )
        .await
        {
            Ok(Ok(true)) => break started,
            Ok(Ok(false)) | Err(_) => {}
            Ok(Err(error)) => tracing::warn!(%error, "leader election acquisition failed"),
        }
        sleep(INTERVAL).await;
    };
    tracing::info!(identity, "acquired controller leadership");
    tokio::select! {
        biased;
        () = renew(&leases, identity, acquired) => Err(LeadershipLost),
        () = controller => Ok(()),
    }
}

#[derive(Default)]
struct Observation(Option<(String, Instant)>);

impl Observation {
    fn expired(&mut self, lease: &Lease, now: Instant) -> bool {
        let Some(version) = lease.resource_version() else {
            return false;
        };
        if self.0.as_ref().is_none_or(|(seen, _)| *seen != version) {
            self.0 = Some((version, now));
        }
        let spec = lease.spec.as_ref();
        if spec
            .and_then(|spec| spec.holder_identity.as_deref())
            .is_none_or(str::is_empty)
        {
            return true;
        }
        // Observe changes locally instead of trusting another pod's wall clock.
        let duration = spec
            .and_then(|spec| spec.lease_duration_seconds)
            .unwrap_or(LEASE_SECONDS)
            .max(LEASE_SECONDS);
        self.0
            .as_ref()
            .is_some_and(|(_, at)| now.duration_since(*at) >= Duration::from_secs(duration as u64))
    }
}

async fn acquire(
    leases: &Api<Lease>,
    identity: &str,
    observation: &mut Observation,
) -> Result<bool, kube::Error> {
    let lease = leases.get(NAME).await?;
    if observation.expired(&lease, Instant::now()) || holder(&lease) == Some(identity) {
        write(leases, lease, identity).await?;
        return Ok(true);
    }
    Ok(false)
}

async fn renew(leases: &Api<Lease>, identity: &str, mut last_success: Instant) {
    loop {
        let deadline = last_success + RENEW_DEADLINE;
        sleep_until(deadline.min(Instant::now() + INTERVAL)).await;
        let started = Instant::now();
        if started >= deadline {
            return;
        }
        match timeout_at(deadline.min(started + REQUEST_TIMEOUT), async {
            let lease = leases.get(NAME).await?;
            if holder(&lease) != Some(identity) {
                return Ok(false);
            }
            write(leases, lease, identity).await?;
            Ok::<_, kube::Error>(true)
        })
        .await
        {
            Ok(Ok(true)) => last_success = started,
            Ok(Ok(false)) => return,
            Ok(Err(error)) => tracing::warn!(%error, "leader election renewal failed"),
            Err(_) => {}
        }
    }
}

fn holder(lease: &Lease) -> Option<&str> {
    lease.spec.as_ref()?.holder_identity.as_deref()
}

async fn write(leases: &Api<Lease>, mut lease: Lease, identity: &str) -> Result<(), kube::Error> {
    let spec = lease.spec.get_or_insert_with(LeaseSpec::default);
    let now = MicroTime(Timestamp::now());
    if spec.holder_identity.as_deref() != Some(identity) {
        spec.acquire_time = Some(now.clone());
        spec.lease_transitions = Some(spec.lease_transitions.unwrap_or(0).saturating_add(1));
        spec.holder_identity = Some(identity.into());
    }
    spec.lease_duration_seconds = Some(LEASE_SECONDS);
    spec.renew_time = Some(now);
    leases.replace(NAME, &PostParams::default(), &lease).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Instant, Lease, LeaseSpec, Observation};
    use std::time::Duration;

    #[test]
    fn a_changed_resource_version_restarts_the_takeover_window() {
        let mut lease = Lease {
            spec: Some(LeaseSpec {
                holder_identity: Some("other".into()),
                lease_duration_seconds: Some(24),
                ..LeaseSpec::default()
            }),
            ..Lease::default()
        };
        lease.metadata.resource_version = Some("1".into());
        let start = Instant::now();
        let mut observation = Observation::default();
        assert!(!observation.expired(&lease, start));
        lease.metadata.resource_version = Some("2".into());
        assert!(!observation.expired(&lease, start + Duration::from_secs(24)));
        assert!(!observation.expired(&lease, start + Duration::from_secs(47)));
        assert!(observation.expired(&lease, start + Duration::from_secs(48)));
    }
}
