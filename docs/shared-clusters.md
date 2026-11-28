# Shared-cluster safeguards

Use these controls for trusted preview workloads. They are not a boundary
for hostile code; run untrusted forks in a separate sandbox cluster without
production credentials.

## Limit each CI identity to its repository

Use a dedicated ServiceAccount in `evanescent-system` named
`preview-repo-<numeric GitHub repository ID>`. Bind it to a Role that grants
only the preview request verbs the job needs. Give each repository its own
identity.

Edit and apply [the optional tenant policy](../manifests/optional/preview-tenants.yaml).
Its ConfigMap maps `repo-<id>` to a comma-separated list of approved template
names, without whitespace. For example, `repo-123: web,worker` lets the account
`preview-repo-123` submit `repo-123-pr-42` with either template. It cannot
change or delete other repositories' requests. Removing an approval does not
block the same repository from deleting its own requests.

This policy covers the `preview-` ServiceAccounts only. Do not grant preview
CI a separate identity that bypasses it. Kubernetes RBAC still controls reads
and applies to every identity. Keep catalog and policy administration separate.

## Limit what pods can access

New workload namespaces enforce Kubernetes Pod Security **Baseline**.
Existing namespaces are not relabeled; drain and recreate them to pick up the
label. Prefer charts that disable automatic ServiceAccount token mounting and
give the pods only preview-specific credentials.

To opt into network isolation, set `EVANESCENT_NETWORK_ISOLATION=true` on the
operator Deployment. The cluster must use a CNI that enforces NetworkPolicy.
Evanescent creates a policy before installing Helm. It permits traffic:

- Between pods in the same environment.
- From namespaces labeled `evanescent.caelurium.github.io/preview-ingress=true`
  to the environment. Apply this label only to trusted ingress namespaces.
- To pods labeled `k8s-app=kube-dns` in `kube-system` on TCP and UDP port 53.

Other pod traffic is denied by default. If the cluster uses a different DNS
setup or a chart needs a specific external dependency, an administrator must
provide that access explicitly. NetworkPolicies are additive. The `kind` smoke
test checks policy creation and traffic through the labeled ingress namespace;
verify allowed and denied traffic with your target CNI as well. Disabling the
option stops creating new policies and does not delete ones already present.
