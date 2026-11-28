# Deploy your own Helm chart

Evanescent deploys charts from an administrator-managed catalog. Teams control
the workloads and dependencies in their charts. An environment request can select
an approved chart and set only the values the admin allows.

## Publish and register a chart

Package the chart with its dependencies and push it to an OCI registry the operator
can reach. The repository's [web fixture](../scripts/fixtures/web) is a working
example with a Deployment, Service, and Ingress. From the repository root:

```sh
helm package scripts/fixtures/web
helm push web-0.2.1.tgz oci://registry.example.com/team/charts
```

Create `catalog.json` using the chart's repository path and the SHA-256 digest
printed by `helm push`. In this example `web` is the key requests select with
`spec.templateRef`. Replace `<hex>` with the digest's hexadecimal part.

```json
{
  "web": {
    "chart": "oci://registry.example.com/team/charts/web@sha256:<hex>",
    "imageRepositories": {"image": "docker.io/library/nginx"},
    "replicaLimits": {"replicaCount": 3},
    "stringChoices": {"message": ["preview", "staging"]}
  }
}
```

Apply the catalog. The operator reads it during reconciliation; no restart is
needed. Existing requests pick up changes on their next check. Custom
deployments using `EVANESCENT_CHART_CATALOG` should move the data to the ConfigMap.

```sh
kubectl -n evanescent-system create configmap evanescent-chart-catalog \
  --from-file=catalog.json --dry-run=client -o yaml | kubectl apply -f -
kubectl apply -f examples/chart-environment.yaml
```

Chart pulls use HTTPS. For private registries, mount a Helm registry credentials
file in the operator pod and set `HELM_REGISTRY_CONFIG` to its path. The catalog
option `plainHttp: true` is intended for disposable development registries.
For HTTP access to the example, [configure an ingress controller](operations.md#ingress).

## What callers can change

- `spec.values.images` maps Helm values paths to image references. Each image
  must match an approved repository exactly and include a `sha256` digest.
- `spec.values.replicas` maps Helm values paths to replica counts from zero up
  to the approved maximum.
- `spec.values.strings` accepts exact choices from `stringChoices`, for example
  `strings: {message: preview}`. All three maps accept dotted paths.
- `spec.templateRef` cannot change once set. Updating an allowed value upgrades
  the existing Helm release. To change the chart for every request using a
  template, update its catalog digest.

Review chart defaults, hooks, and value paths before approving a chart. Helm runs
with [workload namespace permissions](../manifests/rbac.yaml); it cannot install
CRDs or other cluster-scoped resources. A namespace is not a security boundary
for untrusted workloads. Restrict who can edit the catalog and operator Deployment.

Removing a catalog entry blocks installs and upgrades for that template but
does not prevent teardown.

## Private images and application secrets

Helm registry credentials pull the chart, not the workloads' images. For private
images, configure a namespace-local `imagePullSecret` and reference it in the
chart's Pod spec. For application secrets, have cluster-admin automation or an
approved secrets integration provision a Secret in `.status.namespace`, and
reference it by name from the chart. Do not put credentials in a catalog or
environment request: the values are not secret and Helm stores its release state.
Provision credentials before checking readiness; use preview-specific access
rather than copying production credentials into a preview.

## Readiness and cleanup

`.status.namespace` is the workload namespace. For a chart, check that
`.status.stack.ready` is true and `.status.stack.observedGeneration` matches
`.metadata.generation`. That records a successful Helm wait, including chart
Jobs; use Kubernetes workload status and HTTP checks for ongoing health.
`.status.stack.previewUrls` lists explicit routes owned by the Helm release; it
does not verify DNS, TLS, or HTTP reachability. `kubectl describe` on the request
shows Events for provisioning and reconciliation transitions.

Delete the request to tear down the release and namespace. Set `spec.ttlSeconds`
to do this automatically, from 1 second to 365 days. The clock starts at request
creation, not readiness or the last update. You can change or remove the TTL
before deletion starts. `.status.expiresAt` shows the deadline; controller
downtime or an in-flight Helm operation can delay cleanup without resetting it.

If `.status.stack.reason` is `ReleasePending`, Helm recorded an incomplete
operation. Inspect `helm history evanescent -n <workload-namespace>`. For an
interrupted catalog upgrade or rollback, after checking that rolling back is
safe for the application and its data, annotate the environment with
`evanescent.caelurium.github.io/recover-pending-revision=<pending revision>`.
The controller rolls back to the latest prior successful catalog revision and
then reconciles the requested version. The annotation cannot authorize another
pending revision. An interrupted first install has no rollback target; recover
it manually or delete the environment.
