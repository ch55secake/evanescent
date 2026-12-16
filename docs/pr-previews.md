# GitHub PR previews

For a complete caller repository, copy the [example web app](../examples/preview-app)
including its `.github` directory. It builds the PR head, publishes to GHCR,
and passes the immutable digest to the workflow below.

The reusable [PR preview workflow](../.github/workflows/pr-preview.yml)
applies one environment per repository and PR number, waits for that request
generation to pass Helm's checks, and updates one bot comment with the Ingress
URLs. Closing the PR deletes the request; TTL covers missed events.

Build and publish the application image in the caller's CI without cluster
credentials. Supply an image digest from the same PR head, not a tag. Call the
workflow on `pull_request` events `opened`, `synchronize`, `reopened`, and
`closed`. It skips forks and does not check out or execute PR code.

```yaml
preview:
  needs: build
  if: ${{ always() && (github.event.action == 'closed' || needs.build.result == 'success') }}
  permissions:
    pull-requests: write
  uses: ch55secake/evanescent/.github/workflows/pr-preview.yml@REVISION
  with:
    template: web
    image: ${{ needs.build.outputs.image }}
  secrets:
    preview_kubeconfig: ${{ secrets.PREVIEW_KUBECONFIG }}
```

Replace `REVISION` with a commit SHA containing the workflow. The example
assumes your `build` job exposes `outputs.image` and skips builds on close.
The chart must already be [approved](charts.md).

Use a separate cluster identity for CI. An admin can bind the
[example Role](../examples/pr-preview-rbac.yaml) to that identity in
`evanescent-system`. This role can change any request in that control namespace;
use it only for one trust group unless additional admission policy restricts
its requests. Never supply administrator credentials. Prefer a short-lived
identity or kubeconfig from your platform. Do not switch to
`pull_request_target` to grant credentials to fork builds.

The URLs are advertised routes, not HTTP health checks. For a reachability
check from the Actions runner, set `health_domain` to your trusted preview DNS
suffix (for example, `preview.example.com`). The job fetches the first reported
URL under the environment's namespace and that suffix, without following
redirects. The comment reports the HTTP result separately from Helm readiness.
DNS, TLS, and Ingress must already work for the cluster.
