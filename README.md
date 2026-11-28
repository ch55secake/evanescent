# Evanescent

A Kubernetes operator for short-lived application environments. Each
`EphemeralEnvironment` gets its own namespace and can deploy a Helm chart you
bring. Deleting the request or reaching its TTL removes the release and namespace.

## Deploy an environment

[Install the operator](docs/operations.md#install) and
[register an OCI chart](docs/charts.md). The chart defines what runs; the
environment request selects it and supplies approved overrides:

```yaml
apiVersion: evanescent.caelurium.github.io/v1alpha1
kind: EphemeralEnvironment
metadata:
  name: demo-web
  namespace: evanescent-system
spec:
  templateRef: web
  values:
    replicas:
      replicaCount: 2
  ttlSeconds: 3600
```

Once the `web` template is registered, apply the
[complete example](examples/chart-environment.yaml) and inspect its status:

```sh
kubectl apply -f examples/chart-environment.yaml
kubectl -n evanescent-system get ephemeralenvironment demo-web -o yaml
```

Delete `demo-web` to clean up early, or let its TTL expire. For a namespace
without a Helm release, use the [empty-spec example](examples/ephemeral-environment.yaml).

## Try it in kind

On Linux, with Docker running and `kind` 0.33+, `kubectl`, and `curl` installed:

```sh
bash scripts/kind-smoke.sh
```

The test builds the operator and starts a disposable cluster. It checks chart
install and upgrade, Ingress traffic, quotas, and TTL cleanup.

## Guides

- [Chart overrides and readiness](docs/charts.md#what-callers-can-change)
- [Automate PR previews in GitHub Actions](docs/pr-previews.md)
- [Ingress and quotas](docs/operations.md#ingress)
- [Upgrade from the old Postgres demo](docs/operations.md#upgrade-from-the-postgres-demo)
- [Changelog](CHANGELOG.md)
