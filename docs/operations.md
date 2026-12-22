# Operate Evanescent

## Prometheus metrics

Scrape `GET /metrics` on each operator pod's named `metrics` port (9090).
The endpoint is unauthenticated; keep access internal to the cluster.
For a local scrape of a single replica:

```sh
kubectl -n evanescent-system port-forward deployment/evanescent 9090:9090
# In another terminal:
curl -fsS localhost:9090/metrics
```

| Metric | Meaning |
| --- | --- |
| `evanescent_active_environments` | Requests in the leader's watch cache excluding terminating requests, regardless of readiness. Standbys report zero. |
| `evanescent_reconcile_failures_total` | Failed reconciliation attempts, including retries, excluding expected namespace deletion waits. |
| `evanescent_deployment_duration_seconds` | Histogram of Helm install and upgrade command times, including failures but excluding no-op checks. |
| `evanescent_cleanups_total` | Successful cleanup finalizer removals, including requests whose namespace was already absent. |

Use `max` across replicas for the active count. Counters reset on restart;
apply `rate` per pod before summing across replicas. For example, the
95th percentile deployment duration over an hour in one cluster is
`histogram_quantile(0.95, sum by (le) (rate(evanescent_deployment_duration_seconds_bucket[1h])))`.

## Install

Use the image and manifests from the same [release](https://github.com/ch55secake/evanescent/releases).
Installation needs cluster-admin access and a cluster that supports
`ValidatingAdmissionPolicy`. CI tests against Kubernetes 1.37. If you still
have requests from the bundled Postgres demo, [drain or migrate them first](#upgrade-from-the-postgres-demo).

### Install with Helm

For a fresh cluster, run this from a checkout containing `charts/evanescent`.
Set `IMAGE` to the operator image built from that revision. The chart defaults
to `evanescent:dev` for local clusters with the image preloaded.

```sh
helm install evanescent ./charts/evanescent \
  --namespace evanescent-system --create-namespace \
  --set-string "image=${IMAGE:?set IMAGE to the operator image}" --wait
```

Install once per cluster. The control namespace is fixed. Use `--set replicas=2`
for a standby, `--set 'imagePullSecrets[0].name=registry'` for an existing pull
secret, or `--set networkIsolation=true` after configuring
[ingress access](shared-clusters.md). Register [approved charts](charts.md)
separately.

Helm leaves CRDs in place on upgrade and uninstall. Apply the new
`manifests/ephemeralenvironments.crd.yaml` before `helm upgrade` and pass
the updated image and desired settings. Before running
`helm uninstall evanescent -n evanescent-system`, delete all environment
requests and wait for their namespaces to disappear.

### Install with kubectl

Check that `kubectl` points to the intended cluster, then install the CRD and RBAC:

```sh
version=v0.8.0
image="ghcr.io/caelurium/evanescent:$version"
git clone --depth 1 --branch "$version" https://github.com/ch55secake/evanescent.git
cd evanescent
kubectl apply -f manifests/ephemeralenvironments.crd.yaml -f manifests/rbac.yaml
kubectl wait --for=condition=Established --timeout=60s crd/ephemeralenvironments.evanescent.caelurium.github.io
```

v0.8.0 was published under `caelurium` before the repository moved. For a
different version, use the image reference from that release's **Operator
image** run. If you can't pull the image, [build it from the tag](#install-locally-with-kind).

If the GHCR package is private, configure an
[image pull secret](https://kubernetes.io/docs/tasks/configure-pod-container/pull-image-private-registry/)
in `evanescent-system` and attach it to the `evanescent` ServiceAccount before
deploying:

```sh
kubectl set image --local -f manifests/deployment.yaml \
  "evanescent=$image" -o yaml | kubectl apply -f -
kubectl -n evanescent-system rollout status deployment/evanescent --timeout=90s
```

Controller replicas elect a leader using the `evanescent-controller` Lease.
Apply the updated RBAC manifests before upgrading from a release without leader
election, and do not delete the Lease while controllers are running. To run a
standby, scale the Deployment to two replicas. Only the leader reconciles;
failover can take about 24 seconds after the last observed renewal.

Delete all environment requests and wait for cleanup before uninstalling the operator.

## Install locally with kind

For an interactive cluster, build and load the development image instead of
pulling from GHCR. Run from the repository root:

```sh
docker build -t evanescent:dev .
kind create cluster --name evanescent --kubeconfig ./kind.kubeconfig
export KUBECONFIG="$PWD/kind.kubeconfig"
kind load docker-image evanescent:dev --name evanescent
kubectl apply -f manifests/ephemeralenvironments.crd.yaml -f manifests/rbac.yaml
kubectl wait --for=condition=Established --timeout=60s crd/ephemeralenvironments.evanescent.caelurium.github.io
kubectl apply -f manifests/deployment.yaml
kubectl -n evanescent-system rollout status deployment/evanescent --timeout=90s
kubectl apply -f examples/ephemeral-environment.yaml
```

Remove the local cluster with `kind delete cluster --name evanescent --kubeconfig ./kind.kubeconfig`.

## Ingress

For a shared cluster, see [tenant access and pod isolation](shared-clusters.md).

Charts own their `networking.k8s.io/v1` Ingress resources. Install an ingress
controller and choose the class and domain in the `evanescent-ingresses` policy
in [`manifests/rbac.yaml`](../manifests/rbac.yaml). The defaults are
`evanescent-preview` and `preview.example.com`. Configure DNS and TLS separately.

Set `spec.ingressClassName` and use explicit hostnames under the workload
namespace, such as `{{ .Release.Namespace }}.preview.example.com` or
`api.{{ .Release.Namespace }}.preview.example.com`. The policy rejects
wildcards, hostless rules, default backends, and hosts for other environments.
TLS hosts must match the Ingress rules. Add controller-specific annotation keys
to `allowedAnnotations` only after reviewing their effects.

## Resource quotas

Before deploying a chart, Evanescent creates a `ResourceQuota` and `LimitRange`,
both named `evanescent`, in the workload namespace. The defaults allow 20 pods,
4 CPUs and 8 GiB in aggregate requests, and 8 CPUs and 16 GiB in aggregate limits.
Containers without explicit settings get requests of `100m` CPU and `64Mi`
memory, and limits of `250m` CPU and `256Mi` memory.

Administrators can adjust these objects in the workload namespace; the operator
does not overwrite them. Leave room for extra pods during rollouts and Jobs.

## Upgrade from the Postgres demo

v0.8.0 removed the bundled chart and `spec.apiPostgres`. Find existing demo
requests **before** applying the new CRD:

```sh
kubectl -n evanescent-system get ephemeralenvironments \
  -o 'custom-columns=NAME:.metadata.name,POSTGREST:.spec.apiPostgres.apiVersion,NAMESPACE:.status.namespace'
```

Back up any data you need, then delete the old requests while the old controller
is running. Wait for their namespaces to disappear before upgrading. If old and
new stacks need to run side by side, use [v0.7.0](https://github.com/ch55secake/evanescent/releases/tag/v0.7.0)
to create a new `templateRef` request, restore the data there, and verify it before
draining the old request.

If you already upgraded, a legacy release can remain in its workload namespace
with reason `UnmanagedRelease`. Deleting or expiring the request still uninstalls
it. Use a new request for the replacement chart.

## Releases

Conflux reads Conventional Commits and opens a release PR updating the
Cargo version, lockfile and changelog. If prompted on the PR, approve the CI
workflows. After the PR merges, Conflux publishes the source
release and the release workflow calls **Operator image** at the same commit.
It publishes Linux AMD64 and ARM64 images to
`ghcr.io/<owner>/evanescent` under the release tag, not `latest`. Rerun the
workflow for that release if image publication fails.

For local Rust checks, start with `cargo test --locked`. See [AGENTS.md](../AGENTS.md)
for the full CI commands.
