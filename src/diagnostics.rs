use evanescent::environment::{EphemeralEnvironment, EphemeralEnvironmentStatus, StackReason};
use kube::{
    Resource,
    runtime::events::{Event, EventType, Recorder},
};

pub async fn publish(
    recorder: &Recorder,
    env: &EphemeralEnvironment,
    status: &EphemeralEnvironmentStatus,
) {
    let previous = env.status.as_ref();
    let details = if let Some(stack) = &status.stack {
        if previous
            .and_then(|status| status.stack.as_ref())
            .is_some_and(|old| {
                old.reason == stack.reason && old.observed_generation == stack.observed_generation
            })
        {
            return;
        }
        match stack.reason {
            StackReason::ReleaseReady => (
                EventType::Normal,
                "ReleaseReady",
                "Helm finished. Ingress URLs are not HTTP health checks.",
            ),
            StackReason::WorkloadsNotReady => (
                EventType::Warning,
                "WorkloadsNotReady",
                "Check workload status and events in the workload namespace.",
            ),
            StackReason::ReconcileFailed => (
                EventType::Warning,
                "ReconcileFailed",
                "A Kubernetes operation failed. Check the operator logs.",
            ),
            StackReason::HelmFailed => (
                EventType::Warning,
                "HelmFailed",
                "A Helm operation failed. Check workload events and Helm history.",
            ),
            StackReason::TemplateRejected => (
                EventType::Warning,
                "TemplateRejected",
                "Check the template name and override values against the chart catalog.",
            ),
            StackReason::UnmanagedRelease => (
                EventType::Warning,
                "UnmanagedRelease",
                "Use a new environment request to deploy an approved chart.",
            ),
            StackReason::ReleasePending => (
                EventType::Warning,
                "ReleasePending",
                "Inspect Helm history for an interrupted operation.",
            ),
        }
    } else {
        if previous.is_some_and(|old| old.namespace == status.namespace) {
            return;
        }
        (
            EventType::Normal,
            "NamespaceReady",
            "Workload namespace allocated.",
        )
    };
    let event = Event {
        type_: details.0,
        reason: details.1.into(),
        note: Some(details.2.into()),
        action: "Reconcile".into(),
        secondary: None,
    };
    if let Err(error) = recorder.publish(&event, &env.object_ref(&())).await {
        tracing::warn!(%error, "could not publish environment event");
    }
}
