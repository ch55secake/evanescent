# Preview a storefront change

Copy **the contents** of `examples/preview-app/`, including `.github/`, to
the root of a new GitHub repository. This example targets Linux AMD64 nodes
and a cluster reachable from a GitHub-hosted runner. Only give branch write
access to trusted contributors: they can change the workflow.

## Prepare the registry and cluster

1. Push the example to the default branch. Run **Actions → Web preview →
   Run workflow** once. This publishes the initial image without contacting
   Kubernetes. For this public demo, make the GHCR package readable anonymously
   so newly created namespaces can pull it. Its name is `ghcr.io/owner/repo`
   in lowercase.
2. From an Evanescent checkout, use the
   [chart guide](https://github.com/ch55secake/evanescent/blob/main/docs/charts.md)
   to publish `scripts/fixtures/web` and register its digest as `web`.
   Before packaging, set `templates/ingress.yaml` to your cluster's approved
   IngressClass and DNS suffix. Keep the namespace prefix. Set the catalog
   entry's `imageRepositories.image` to the **application** repository
   (`ghcr.io/owner/repo`, without a tag or digest), not the chart repository.
   Merge the entry into the existing catalog if the cluster is shared.
3. Configure the runner's `PREVIEW_KUBECONFIG` repository secret following
   the [scoped CI instructions](https://github.com/ch55secake/evanescent/blob/main/docs/pr-previews.md).
   Use a dedicated identity with permission to manage preview requests only.
   If the runner can reach the preview URLs, set the `PREVIEW_DOMAIN` Actions
   variable to the DNS suffix without a wildcard or scheme to enable HTTP checks.

## Try the lifecycle

Open a same-repository PR changing the free-shipping threshold in `index.html`.
Follow the bot comment's URL and compare the displayed commit with the PR head.
Push a second change: the same comment and URL should show the updated preview.
Closing the PR skips the build and requests deletion. Verify that the request
`repo-<numeric-repository-id>-pr-<number>` disappears from `evanescent-system`.
The default 24-hour TTL starts at creation, not at the latest push.

Fork PRs skip both jobs. The build publishes an image without cluster credentials;
only the pinned reusable workflow receives the kubeconfig.
